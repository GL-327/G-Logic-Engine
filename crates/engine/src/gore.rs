use crate::ballistics::Substance;
use crate::context::{longest_axis, Object, ObjectId};
use crate::film;
use glam::{IVec3, Mat3, Mat4, Vec2, Vec3, Vec4};
use glengine_physics::{Arena, Body, BodyHandle, RayHit, Rng, Shape, World};
use glengine_render::{Decal, DecalKind, Particle, Surface};
use rayon::prelude::*;
use std::collections::VecDeque;

const BLOOD: Vec4 = Vec4::new(0.16, 0.004, 0.003, 1.0);
const GLASS_DUST: Vec4 = Vec4::new(0.7, 0.8, 0.76, 0.5);
const MAX_DROPS: usize = 3000;
/// Most fire, smoke, flash, ring and splinter particles added in a frame, so a chain of blasts can't stall one.
const MOST_EFFECT_PER_FRAME: usize = 320;
/// How many pieces of pools feel for the ground under them in one frame, for a 4-core CPU budget. The rest wait their turn.
const MOST_FEELING: usize = 24;
/// Half as thick as the slab of room a mark of blood on a floor or a wall is painted through, m: enough for what's uneven in
/// them, and not what's stood on them.
const THICK: f32 = 0.04;
/// What one piece of a pool holds before it's two, m³: a disc some 6 cm across, which is about how broad a pool's lobes are.
const PIECE: f32 = 6e-6;
/// How far a piece moves before it feels for the ground again, m.
const FEELS_EVERY: f32 = 0.015;
/// Estimate: a run down a wall looks for the floor every 4th frame (staggered across frames).
const SAMPLE_STRIDE: u32 = 4;
/// Estimate: porous wood, carpet, fabric and soil hold ~3 mm equivalent thickness when soaked.
const SOAK_DEPTH: f32 = 0.003;
/// How deep blood stands on a hard floor, m: 1.44 ± 0.19 mm on tile (Smith, Nicloux and Brutin 2020), and rather more on
/// what's less even. A litre covers a little over half a square meter.
const POOL_DEPTH: f32 = 0.0017;
/// Estimate: high contact angle on glass and gloss paint keeps blood roughly twice as deep as a pool.
const BEAD_DEPTH: f32 = 0.0045;
/// Blood's viscosity sheared hard, Pa·s (Alexy et al. 2022), and its surface tension, N/m (RESEARCH.md, a snippet).
const VISCOSITY: f32 = 0.005;
const TENSION: f32 = 0.058;
/// Estimates: a stain on a wall holds a film this deep, m, and the rest runs down, leaving a track this wide, m,
/// that takes this much blood a meter, m³ (a tenth of a millimeter deep).
const FILM: f32 = 1.5e-4;
const TRACK_WIDTH: f32 = 0.0035;
const TRACK: f32 = 3.5e-7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stay {
    Pool,
    Bead,
    SoakGrain,
    SoakWeave,
}

impl Stay {
    fn mode(self) -> f32 {
        match self {
            Stay::Pool => 0.0,
            Stay::Bead => 1.0,
            Stay::SoakGrain => 2.0,
            Stay::SoakWeave => 3.0,
        }
    }

    fn soaks(self) -> bool {
        matches!(self, Stay::SoakGrain | Stay::SoakWeave)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum DropKind {
    Blood,
    Mist,
    /// Crushed glass from a bullet hole. Lands without leaving a stain.
    Glass,
    /// Bits of brick, stone or mortar knocked out by a blow.
    Grit,
    /// The cloud of fine powder that comes off with them and hangs in the air.
    Dust,
    /// A hot metal spark that bounces once or twice before cooling.
    Spark,
    /// A splinter of wood: thrown like grit but drawn as a streak. Life ahead is in `volume`.
    Splinter,
    /// Burning gas that swells and cools to nothing. Its whole life is kept in `volume`.
    Fire,
    /// Soot that rises and spreads. Its whole life is kept in `volume`.
    Smoke,
    /// The muzzle's flash, drawn as a starburst. Its whole life is kept in `volume`.
    Flash,
    /// A shock wave drawn as a ring facing the camera. Its whole life is kept in `volume`.
    Ring,
}

struct Drop {
    position: Vec3,
    velocity: Vec3,
    radius: f32,
    life: f32,
    kind: DropKind,
    /// Grit and dust only; blood and glass have their own.
    color: Vec4,
    /// Blood it carries, m³. A bleeding wound's drops share the volume it's losing.
    volume: f32,
    /// Its place in the stream it left a vessel in, while it's still joined to the ones either side of it.
    strand: Option<Strand>,
}

/// A point of a stream of blood: which stream and how manieth, how thick the column was where it left, m, and how long
/// that holds together, s.
#[derive(Clone, Copy)]
struct Strand {
    stream: u32,
    place: u32,
    thick: f32,
    holds: f32,
}

/// What a bullet leaves on what it hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Brick, stone, concrete, plaster: a pale broken crater round a dark hole.
    Crater,
    /// A bright-lipped hole, or a splash of lead if it didn't get through.
    Metal,
    /// A dark hole with torn fibers round it.
    Wood,
    Hole,
}

/// What a mark of blood is drawn as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    /// A pool, a patch soaked in or a smear: a blot with a lobed edge.
    Blot,
    /// Where a drop struck: how many spines it threw out round its rim, and how far it skimmed (0 square on,
    /// towards 1 at a low angle), which is how long its tail is.
    Stain { spines: f32, skim: f32 },
    /// A length of a streak something bloody left as it slid, which joins the ones before and after it: how far along the
    /// streak its middle is, m, and how deep a film it is, m.
    Streak { along: f32, film: f32 },
    /// Pressed there by a foot or a hand, the left one or the right, and how deep, m.
    Print { of: Print, left: bool, film: f32 },
}

/// What printed blood on something by being put down on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Print {
    Shoe,
    Foot,
    Hand,
}

#[derive(Clone, Copy, Debug)]
pub struct Splat {
    pub transform: Mat4,
    /// The body it's on, if that can move, and the world seen from it when the splat was made.
    pub on: Option<(BodyHandle, Mat4)>,
    pub kind: DecalKind,
    pub age: f32,
    pub seed: f32,
    /// Blood pooled in it, m³: a pool on a floor gathers what lands near it. Zero for a stain.
    pub pool: f32,
    /// Blood soaked into a porous surface, m³. Zero for standing pools and non-blood marks.
    pub(crate) soaked: f32,
    pub(crate) stay: Stay,
    flow: Vec3,
    stretch: f32,
    trail: f32,
    settled: bool,
    slope: Vec3,
    /// Part of a pool: where it last felt for the ground, the wall it's up against (its normal, zero for none), and how
    /// many frames it's lain still.
    felt: Vec3,
    wall: Vec3,
    still: u8,
    pub(crate) form: Form,
    /// Blood in a stain, m³.
    held: f32,
    /// On a wall: blood the stain can't hold and that hasn't run down yet, m³, how far it has run, m, and where
    /// it met a floor.
    run: f32,
    ran: f32,
    foot: Option<(BodyHandle, Vec3)>,
}

impl Splat {
    /// Puts a piece of a pool at `at` on a floor that faces `up`, as wide as what's in it spreads.
    fn lay_pool(&mut self, at: Vec3, up: Vec3) {
        let size = pool_radius(self.pool, self.stay) * 2.0;
        let along = if self.flow.length_squared() > 1e-6 { self.flow } else { self.transform.x_axis.truncate() };
        self.transform = oriented_transform(at, up, along, size * self.stretch.sqrt(), size / self.stretch.sqrt(), THICK);
    }
}

fn splat_base(transform: Mat4, kind: DecalKind, seed: f32, on: Option<(BodyHandle, Mat4)>) -> Splat {
    Splat {
        transform,
        on,
        kind,
        age: 0.0,
        seed,
        pool: 0.0,
        soaked: 0.0,
        stay: Stay::Pool,
        flow: Vec3::ZERO,
        stretch: 1.0,
        trail: 0.0,
        settled: true,
        slope: Vec3::ZERO,
        felt: Vec3::INFINITY,
        wall: Vec3::ZERO,
        still: 0,
        form: Form::Blot,
        held: 0.0,
        run: 0.0,
        ran: 0.0,
        foot: None,
    }
}

/// How a cut vessel or organ bleeds.
#[derive(Clone, Copy, Debug)]
pub struct Bleed {
    /// Droplets a second at first.
    pub rate: f32,
    /// How fast the blood leaves the wound (m/s).
    pub speed: f32,
    /// Arterial blood spurts with each heartbeat; venous blood pours.
    pub pulsing: bool,
    /// Seconds until it has as good as stopped.
    pub duration: f32,
    /// Blood lost through it at resting blood pressure, mL/s.
    pub flow: f32,
    /// What's left of that once the vessel's own wall has clamped down on the cut end, 0 to 1.
    pub tone: f32,
}

/// Blood's density, kg/m³.
const DENSITY: f32 = 1060.0;
const PA_PER_MMHG: f32 = 133.3;
/// Systolic pressure at rest, mmHg, which an artery's `Bleed::speed` is given at.
const SYSTOLIC: f32 = 120.0;
/// Pressure in the big veins at the level of the heart, mmHg, which a vein's is given at.
const VENOUS: f32 = 8.0;
/// What's left in the vessels with the heart stopped, mmHg (Guyton's mean circulatory filling pressure).
const FILLING: f32 = 7.0;
/// Seconds a cut muscular artery takes to clamp down. An estimate.
const SPASM: f32 = 20.0;

impl Bleed {
    /// A vessel of `radius` (m) opened, cut right across if `severed` and holed in the side if not.
    ///
    /// Blood leaves at v = c·√(2P/ρ) (Torricelli, with a loss c at the ragged end): 5.5 m/s from an
    /// artery at a systolic 120 mmHg and 1.4 m/s from a vein at 8 mmHg with nothing lost. The big
    /// elastic arteries (aorta, carotid, subclavian, iliac, femoral: wider than about 6 mm) have too
    /// little muscle in their walls to shut and stand open, c about 0.6, so a spurt carries a meter or
    /// so. Smaller ones are mostly muscle: cut across, the end draws back into the tissue and clamps
    /// down to a fifth of its flow over some twenty seconds, which is why a severed wrist artery
    /// often stops by itself while one that's only nicked, held open by the rest of its wall, doesn't.
    /// The flows are what an opening 0.4 of the radius passes at 2.2 m/s, set so a cut femoral artery
    /// kills in minutes. Small vessels clot within a minute or two; big ones keep going until the
    /// pressure behind them fails. The loss, the clamping and its time are estimates.
    pub fn vessel(radius: f32, arterial: bool, severed: bool) -> Bleed {
        let elastic = arterial && radius > 0.0032;
        let pressure = if arterial { SYSTOLIC } else { VENOUS } * PA_PER_MMHG;
        let free = (2.0 * pressure / DENSITY).sqrt();
        let flow = std::f32::consts::PI * (0.4 * radius).powi(2) * 0.4 * free * 1e6;
        let tone = if arterial && !elastic && severed { 0.2 } else { 1.0 };
        Bleed { rate: (flow * 12.0).min(300.0), speed: if elastic { 0.6 } else { 0.4 } * free, pulsing: arterial, duration: (radius * 1.5e5).clamp(30.0, 900.0), flow, tone }
    }

    /// Blood that pours or oozes with nothing behind it but the weight of what's above.
    pub fn pour(rate: f32, speed: f32, duration: f32, flow: f32) -> Bleed {
        Bleed { rate, speed, pulsing: false, duration, flow, tone: 1.0 }
    }

    /// Whether it leaves the wound as a stream, pumped or poured, and doesn't only well up and run: what comes at much over a
    /// milliliter a second has nowhere else to go (an estimate).
    fn streams(&self) -> bool {
        self.pulsing || self.flow > 1.2
    }

    /// How much of its flow wells up over the edge of the wound and runs, mL/s: all of what only oozes, and what a stream
    /// leaves behind it, as much as finds its way out beside it (estimates).
    pub(crate) fn welling(&self) -> f32 {
        if self.streams() { (self.flow * 0.4).min(1.6) } else { self.flow }
    }

    /// How much of its first flow is still coming `time` seconds on: the wall clamps down, then it clots.
    pub fn open(&self, time: f32) -> f32 {
        let clamped = self.tone + (1.0 - self.tone) * (-time / SPASM).exp();
        clamped * (1.0 - time / self.duration).max(0.0)
    }
}

/// A person's circulation, as their wounds feel it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pulse {
    /// Mean arterial pressure, mmHg.
    pub(crate) pressure: f32,
    pub(crate) beating: bool,
    /// How far through the beat the heart is, 0 to 1.
    pub(crate) phase: f32,
    /// How high the heart is, m.
    pub(crate) heart: f32,
    /// Oxygen in the arterial blood, 0 to 1 of normal.
    pub(crate) saturation: f32,
}

impl Pulse {
    const RESTING: Pulse = Pulse { pressure: 93.0, beating: true, phase: 0.0, heart: 0.0, saturation: 1.0 };

    /// Pressure in an artery `below` meters under the heart, mmHg. It beats between the diastolic and systolic
    /// either side of the mean, a third and two thirds of the pulse pressure away; that's 40 mmHg at rest and
    /// narrows as the pressure fails (ATLS). The column of blood between adds 78 mmHg a meter.
    fn arterial(&self, below: f32) -> f32 {
        let beat = if self.beating { 40.0 * (self.pressure / 93.0).powf(1.5) } else { 0.0 };
        (self.pressure + beat * (pulse_wave(self.phase) - 1.0 / 3.0) + column(below)).max(FILLING)
    }

    /// Pressure in a vein there. Above the heart a vein is slack and all but empty.
    fn venous(&self, below: f32) -> f32 {
        (VENOUS * (self.pressure / 93.0).clamp(0.4, 1.0) + column(below)).max(0.5)
    }
}

/// Blood fresh from an artery is scarlet with the oxygen in it and from a vein dark; short of oxygen it's all dark.
fn blood_color(arterial: bool, saturation: f32) -> Vec4 {
    const SCARLET: Vec4 = Vec4::new(0.24, 0.006, 0.004, 1.0);
    const DARK: Vec4 = Vec4::new(0.1, 0.003, 0.006, 1.0);
    DARK.lerp(SCARLET, if arterial { saturation } else { 0.2 * saturation })
}

/// The weight of `below` meters of blood, mmHg.
fn column(below: f32) -> f32 {
    DENSITY * 9.81 * below / PA_PER_MMHG
}

/// The pressure in an artery over a beat, 0 at its lowest to 1 at its peak: up in the first eighth as the
/// ventricle empties, then running down, with the small second rise as the aortic valve shuts.
fn pulse_wave(phase: f32) -> f32 {
    if phase < 0.12 {
        let x = phase / 0.12;
        return x * x * (3.0 - 2.0 * x);
    }
    let notch = 0.12 * (-((phase - 0.42) / 0.05).powi(2)).exp();
    ((-(phase - 0.12) / 0.3).exp() + notch).min(1.0)
}

struct Bleeder {
    body: BodyHandle,
    /// Where the wound is and the way it faces, in the body's space.
    point: Vec3,
    dir: Vec3,
    bleed: Bleed,
    time: f32,
    pending: f32,
    /// The person it's on, whose blood pressure drives it.
    person: Option<usize>,
    /// Blood lost since its last drops went out, m³, which they carry between them.
    owed: f32,
    /// Which stream an artery's blood leaves in, how many drops have gone out in it, where its mouth is now, how
    /// thick the column leaving it is, m (zero when there's none), and the velocity the column's last point left with.
    id: u32,
    sent: u32,
    mouth: Vec3,
    column: f32,
    out: Vec3,
    /// The way the wound has faced and the speed it has moved at over the last tenth of a second or so, which is
    /// what its blood leaves with.
    aim: Vec3,
    drift: Vec3,
}

/// What a wound lets go in one step.
struct Gush {
    origin: Vec3,
    dir: Vec3,
    carried: Vec3,
    count: usize,
    speed: f32,
    volume: f32,
    color: Vec4,
    /// For an artery: its stream, the place in it of the first of these, and the column's radius.
    stream: Option<(u32, u32, f32)>,
    /// Where the wound was and the velocity its column left with at the end of the last step, if it had one then.
    before: Option<(Vec3, Vec3)>,
    /// How many fine drops it throws off round itself.
    fringe: f32,
}

/// Blood droplets, mist, splats and wounds that keep pumping. Also carries glass dust, since it's
/// the same falling-droplet simulation.
pub struct Gore {
    drops: Vec<Drop>,
    splats: VecDeque<Splat>,
    skids: VecDeque<Splat>,
    bleeders: Vec<Bleeder>,
    rng: Rng,
    pub max_splats: usize,
    pub max_skids: usize,
    /// Each person's circulation, which drives their wounds.
    pub(crate) pulses: Vec<Pulse>,
    /// Where each person has a hand on a wound, and how much of its bleeding that holds back.
    pub(crate) pressed: Vec<Option<(Vec3, f32)>>,
    /// Blood that landed on a dynamic body since the last call to `take_stains`: the body, where
    /// in its space, the drop's radius and the blood in it, m³.
    stains: Vec<(BodyHandle, Vec3, f32, f32)>,
    tick: u32,
    effects_this_frame: usize,
    streams: u32,
    /// When the clock that blood on people is stamped by last started.
    film_from: f32,
    /// Where the marks are, for what lands to find them by; none while it's out of date.
    near: Option<Near>,
}

/// What that clock says: ticks since it started, and whether it's just been put back by `film::REWIND` of them.
pub(crate) struct FilmClock {
    pub(crate) tick: f32,
    pub(crate) rewound: bool,
}

impl Default for Gore {
    fn default() -> Self {
        Self {
            drops: Vec::new(),
            splats: VecDeque::new(),
            skids: VecDeque::new(),
            bleeders: Vec::new(),
            rng: Rng::new(0xB100D),
            max_splats: 4000,
            max_skids: 1500,
            pulses: Vec::new(),
            pressed: Vec::new(),
            stains: Vec::new(),
            tick: 0,
            effects_this_frame: 0,
            streams: 0,
            film_from: 0.0,
            near: None,
        }
    }
}

impl Gore {
    pub fn spray(&mut self, origin: Vec3, dir: Vec3, count: usize, speed: f32, spread: f32) {
        for _ in 0..count {
            if self.drops.len() >= MAX_DROPS {
                break;
            }
            let velocity = self.rng.cone(dir, spread) * speed * self.rng.range(0.4, 1.2);
            // spatter is mostly drops 1-4 mm across, with a few bigger
            let radius = 0.0006 + 0.004 * self.rng.f32().powi(3);
            let volume = 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
            self.drops.push(Drop { position: origin, velocity, radius, life: 6.0, kind: DropKind::Blood, color: BLOOD, volume, strand: None });
        }
    }

    /// Blood driven out of a vessel over a step of `dt`: one column, marked by points that left evenly through
    /// the step, the last of them still at the wound. Each will be a drop when it breaks up, and no two the same: how much
    /// of the column goes into each is as good as chance.
    fn jet(&mut self, gush: &Gush, gravity: Vec3, dt: f32) {
        let Some((stream, first, thick)) = gush.stream else { return };
        let now = gush.dir * gush.speed + gush.carried;
        // each point left from where the wound was when it left, with the velocity it had then: the wound sinks and
        // turns as they react, and a step's points all laid out from where it is now, the way it faces now, stood in
        // a straight length with a step to the next
        let (from, then) = gush.before.unwrap_or((gush.origin, now));
        for k in 0..gush.count {
            if self.drops.len() >= MAX_DROPS {
                break;
            }
            let back = (gush.count - 1 - k) as f32 / gush.count as f32;
            let ago = back * dt;
            let out = now.lerp(then, back);
            let position = gush.origin.lerp(from, back) + out * ago + gravity * (0.5 * ago * ago);
            let velocity = out + gravity * ago;
            let strand = Some(Strand { stream, place: first + k as u32, thick, holds: breakup_time(thick) });
            // shares of a length cut at random come out exponential; none is more than a bit over twice the average, so what
            // would be is lost to the rest, a ninth of it
            let share = (-(1.0 - self.rng.f32()).max(1e-3).ln()).clamp(0.03, 2.2) / 0.89;
            let volume = gush.volume * share;
            self.drops.push(Drop { position, velocity, radius: drop_radius(volume), life: 6.0 - ago, kind: DropKind::Blood, color: gush.color, volume, strand });
        }
    }

    /// The fine drops a stream under pressure throws off round itself where it leaves.
    fn fringe(&mut self, gush: &Gush, count: usize) {
        for _ in 0..count {
            if self.drops.len() >= MAX_DROPS {
                return;
            }
            let velocity = self.rng.cone(gush.dir, 0.3) * gush.speed * self.rng.range(0.45, 1.15) + gush.carried;
            let radius = 2.5e-4 + 7e-4 * self.rng.f32().powi(3);
            self.drops.push(Drop { position: gush.origin, velocity, radius, life: 5.95, kind: DropKind::Blood, color: gush.color, volume: 4.19 * radius.powi(3), strand: None });
        }
    }

    /// Blood coughed out: fine drops and a little mist, bright and thinned with air.
    pub(crate) fn cough(&mut self, lips: Vec3, dir: Vec3, carried: Vec3, count: usize, speed: f32) {
        let start = self.drops.len();
        self.spray(lips, dir, count, speed, 0.35);
        for d in &mut self.drops[start..] {
            d.velocity += carried;
            d.radius = d.radius.min(0.0015);
            d.color = blood_color(true, 1.0);
        }
        self.mist(lips + dir * 0.05, dir, count / 6);
    }

    pub(crate) fn film_clock(&mut self, time: f32) -> FilmClock {
        // a world that's started again starts the clock again
        if time < self.film_from {
            self.film_from = 0.0;
        }
        let rewound = time - self.film_from > film::LAST_TICK * film::TICK;
        if rewound {
            self.film_from += film::REWIND as f32 * film::TICK;
        }
        FilmClock { tick: ((time - self.film_from) / film::TICK).min(film::LAST_TICK), rewound }
    }

    /// A drop that's gathered under something and fallen off it.
    #[cfg(test)]
    pub(crate) fn drip(&mut self, from: Vec3, velocity: Vec3) {
        self.fall(from, velocity, 5e-8);
    }

    /// `volume` m³ of blood dropping off, in drops no bigger than hold together.
    fn fall(&mut self, from: Vec3, velocity: Vec3, volume: f32) {
        let count = (volume / 1.2e-7).ceil().clamp(1.0, 4.0);
        for k in 0..count as usize {
            if self.drops.len() >= MAX_DROPS {
                return;
            }
            let volume = volume / count;
            // one after another
            let position = from + Vec3::NEG_Y * (0.006 * k as f32);
            self.drops.push(Drop { position, velocity, radius: drop_radius(volume), life: 5.8, kind: DropKind::Blood, color: BLOOD, volume, strand: None });
        }
    }

    /// Blood come to the lowest part of someone: it falls, or where they're down on the floor or stood on it, runs out
    /// onto that.
    pub(crate) fn drip_off(&mut self, world: &World, objects: &Arena<Object>, from: Vec3, velocity: Vec3, volume: f32) {
        let ground = |handle: BodyHandle, b: &Body| !b.is_dynamic() || (b.is_sleeping() && !on_flesh(objects, handle, b));
        // they sink into what they lie on by a few millimetres, so it's looked for from above
        match world.raycast_filtered(from + Vec3::Y * 0.05, Vec3::NEG_Y, 0.07, ground) {
            Some(hit) => self.land(world, objects, hit.body, hit.point, hit.normal, 0.0022, Vec3::NEG_Y * 0.3, volume),
            None => self.fall(from, velocity, volume),
        }
    }

    /// What a bullet throws out of someone along `dir` with `joules` left in them: a cone of fine drops, faster and finer the
    /// harder it hit, that spatters what's behind, with a few big ones among them.
    pub(crate) fn spatter(&mut self, origin: Vec3, dir: Vec3, joules: f32) {
        // about a drop for each few joules, up to what a rifle gives (estimates, as are the speeds: high-speed film of
        // forward spatter has its front at some tens of meters a second)
        let hard = (joules / 1500.0).clamp(0.05, 1.0);
        for _ in 0..(60.0 + 300.0 * hard) as usize {
            if self.drops.len() >= MAX_DROPS {
                return;
            }
            let small = self.rng.f32();
            let radius = 0.0003 + 0.0022 * (1.0 - small).powi(4);
            // the fine ones start quickest, and the air stops them soonest
            let speed = (6.0 + 24.0 * hard.sqrt() * small) * self.rng.range(0.5, 1.2);
            let velocity = self.rng.cone(dir, 0.55) * speed;
            self.drops.push(Drop { position: origin, velocity, radius, life: 6.0, kind: DropKind::Blood, color: BLOOD, volume: 4.19 * radius.powi(3), strand: None });
        }
    }

    pub fn mist(&mut self, origin: Vec3, dir: Vec3, count: usize) {
        for _ in 0..count {
            if self.drops.len() >= MAX_DROPS {
                break;
            }
            let velocity = self.rng.cone(dir, 0.9) * self.rng.range(0.5, 3.0);
            let radius = self.rng.range(0.04, 0.14);
            self.drops.push(Drop { position: origin, velocity, radius, life: self.rng.range(0.3, 0.8), kind: DropKind::Mist, color: BLOOD, volume: 0.0, strand: None });
        }
    }

    /// Glass crushed out of a bullet hole. Most of it follows the bullet out the back at about
    /// `speed`, and some blows back towards the shooter, as high-speed footage of shot windows shows.
    pub fn glass_dust(&mut self, point: Vec3, dir: Vec3, speed: f32, count: usize) {
        for i in 0..count {
            if self.drops.len() >= MAX_DROPS {
                break;
            }
            let velocity = if i % 10 < 7 {
                self.rng.cone(dir, 0.4) * speed * self.rng.range(0.5, 1.5)
            } else {
                self.rng.cone(-dir, 0.8) * self.rng.range(1.0, 6.0)
            };
            let radius = self.rng.range(0.0005, 0.003);
            self.drops.push(Drop { position: point, velocity, radius, life: 4.0, kind: DropKind::Glass, color: GLASS_DUST, volume: 0.0, strand: None });
        }
    }

    /// Grit and a puff of dust from brick or stone breaking at `point`, thrown out along `dir`.
    /// `amount` is about 1 for a whole brick crumbling.
    pub fn dust(&mut self, point: Vec3, dir: Vec3, color: Vec3, amount: f32) {
        for _ in 0..(30.0 * amount) as usize {
            if self.drops.len() >= MAX_DROPS {
                return;
            }
            let velocity = self.rng.cone((dir + Vec3::Y * 0.3).normalize_or(Vec3::Y), 0.9) * self.rng.range(1.0, 5.0);
            let radius = self.rng.range(0.002, 0.008);
            let shade = color * self.rng.range(0.8, 1.1);
            self.drops.push(Drop { position: point, velocity, radius, life: 4.0, kind: DropKind::Grit, color: shade.extend(1.0), volume: 0.0, strand: None });
        }
        // dust is paler and greyer than what it came off, and lots of thin puffs look like dust where a
        // few thick ones look like paint
        let pale = color.lerp(Vec3::splat(0.62), 0.55);
        for _ in 0..(14.0 * amount).ceil() as usize {
            if self.drops.len() >= MAX_DROPS {
                break;
            }
            let velocity = self.rng.cone(dir, 1.4) * self.rng.range(0.4, 2.6);
            let radius = self.rng.range(0.1, 0.32) * amount.sqrt().max(0.5);
            let life = self.rng.range(0.7, 2.6);
            self.drops.push(Drop { position: point, velocity, radius, life, kind: DropKind::Dust, color: pale.extend(0.1), volume: 0.0, strand: None });
        }
    }

    /// Bullet through flesh: a little back-spatter, a mist puff and a bigger exit spray.
    pub fn wound(&mut self, point: Vec3, normal: Vec3, shot_dir: Vec3) {
        self.spray(point, normal, 12, 2.5, 0.6);
        self.spray(point, shot_dir, 40, 6.0, 0.35);
        self.mist(point, shot_dir, 6);
    }

    /// Something fleshy just came apart.
    pub fn burst(&mut self, point: Vec3, amount: f32) {
        let count = (120.0 * amount) as usize;
        for _ in 0..4 {
            let dir = self.rng.unit_vector() + Vec3::Y * 0.5;
            self.spray(point, dir.normalize(), count / 4, 5.0 * amount.sqrt(), 0.7);
        }
        self.mist(point, Vec3::Y, (12.0 * amount) as usize);
    }

    /// An open wound on a rigid body that spurts for `duration` seconds.
    pub fn attach_bleeder(&mut self, body: BodyHandle, local_point: Vec3, local_dir: Vec3, duration: f32) {
        self.attach_body_bleeder(body, local_point, local_dir, Bleed { rate: 90.0, speed: 2.0, pulsing: true, duration, flow: 8.0, tone: 1.0 });
    }

    /// A wound on a rigid body at `local_point`, bleeding along `local_dir` (both in its space).
    pub fn attach_body_bleeder(&mut self, body: BodyHandle, local_point: Vec3, local_dir: Vec3, bleed: Bleed) {
        self.streams += 1;
        let dir = local_dir.normalize_or(Vec3::Y);
        self.bleeders.push(Bleeder { body, point: local_point, dir, bleed, time: 0.0, pending: 0.0, person: None, owed: 0.0, id: self.streams, sent: 0, mouth: Vec3::ZERO, column: 0.0, out: Vec3::ZERO, aim: Vec3::ZERO, drift: Vec3::ZERO });
    }

    /// A wound on a person, which bleeds as hard as their blood pressure pushes it.
    pub(crate) fn attach_person_bleeder(&mut self, person: usize, body: BodyHandle, local_point: Vec3, local_dir: Vec3, bleed: Bleed) {
        self.attach_body_bleeder(body, local_point, local_dir, bleed);
        self.bleeders.last_mut().unwrap().person = Some(person);
    }

    /// Wounds on `body`, which has come to pieces, go with whichever piece `to` says has a point of it, and where
    /// on that.
    pub(crate) fn rehang(&mut self, body: BodyHandle, to: impl Fn(Vec3) -> (BodyHandle, Vec3)) {
        for b in self.bleeders.iter_mut().filter(|b| b.body == body) {
            (b.body, b.point) = to(b.point);
        }
    }

    /// Blood that has landed on moving bodies since the last call.
    pub(crate) fn take_stains(&mut self) -> Vec<(BodyHandle, Vec3, f32, f32)> {
        std::mem::take(&mut self.stains)
    }

    pub fn splat(&mut self, point: Vec3, normal: Vec3, size: f32, smear: Vec3) {
        let transform = decal_transform(point, normal, size, smear, 0.12);
        let seed = self.rng.range(0.0, 100.0);
        self.push_splat(splat_base(transform, DecalKind::Blood, seed, None));
    }

    /// Puts a pool of so much blood, m³, on a floor.
    #[cfg(test)]
    pub(crate) fn spill(&mut self, at: Vec3, volume: f32) {
        self.splat(at, Vec3::Y, 0.3, Vec3::ZERO);
        if let Some(splat) = self.splats.back_mut() {
            splat.pool = volume;
        }
    }

    /// Whether there's any blood about that's still wet enough to be picked up.
    pub(crate) fn any_wet(&self) -> bool {
        self.splats.iter().any(|s| s.age < WET && s.pool + s.held > 0.0)
    }

    /// What something set down at `point` comes away with of the blood standing there, up to `most`, m³; none if none is.
    pub(crate) fn take_up(&mut self, point: Vec3, most: f32) -> Option<f32> {
        let marks: Vec<usize> = self.marks_near(point).collect();
        let i = marks.into_iter().find(|&i| {
            let s = &self.splats[i];
            let up = s.transform.y_axis.truncate().normalize_or_zero();
            let off = s.transform.w_axis.truncate() - point;
            let reach = if s.pool > 0.0 { pool_radius(s.pool, s.stay) + 0.02 } else { s.transform.z_axis.truncate().length() * 0.4 };
            s.age < WET && s.pool + s.held > 1e-9 && off.dot(up).abs() < 0.05 && (off - up * off.dot(up)).length() < reach
        })?;
        let from = &mut self.splats[i];
        // no more than a bit of it at each step, so what's walked through a pool isn't gone with the first shoe
        let taken = most.min(0.05 * (from.pool + from.held));
        if from.pool > 0.0 {
            from.pool -= taken;
        } else {
            from.held -= taken;
        }
        Some(taken)
    }

    /// A length `far` of the streak something `wide` left sliding `way` over a surface that faces `out`, ending at `to`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn streak(&mut self, to: Vec3, out: Vec3, way: Vec3, far: f32, wide: f32, film: f32, along: f32, seed: f32) {
        // each is twice as long as it went, and fades to nothing at both ends, so with the next they add up to one streak
        let transform = oriented_transform(to - way * (0.5 * far), out, way, 2.0 * far, wide, THICK);
        self.push_splat(Splat { form: Form::Streak { along: along - 0.5 * far, film }, ..splat_base(transform, DecalKind::Blood, seed, None) });
    }

    /// Where a foot or a hand `long` was put down: `lies` has the way its toes or fingers point first and the way the surface
    /// faces second.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn print(&mut self, of: Print, lies: Mat3, at: Vec3, long: f32, left: bool, film: f32, seed: f32) {
        let transform = oriented_transform(at, lies.y_axis, lies.x_axis, 1.2 * long, 0.84 * long, THICK);
        self.push_splat(Splat { form: Form::Print { of, left, film }, ..splat_base(transform, DecalKind::Blood, seed, None) });
    }

    pub fn scorch(&mut self, point: Vec3, normal: Vec3, size: f32) {
        let transform = decal_transform(point, normal, size, Vec3::ZERO, 0.1);
        let seed = self.rng.range(0.0, 100.0);
        self.push_splat(splat_base(transform, DecalKind::Scorch, seed, None));
    }

    /// A bullet's mark, `radius` m across its broken edge to the middle, that goes with whatever it's on.
    pub(crate) fn bullet_mark(&mut self, mark: Mark, point: Vec3, normal: Vec3, radius: f32, on: Option<(BodyHandle, Mat4)>) {
        let kind = match mark {
            Mark::Crater => DecalKind::Crater,
            Mark::Metal => DecalKind::MetalHole,
            Mark::Wood => DecalKind::WoodHole,
            Mark::Hole => DecalKind::Hole,
        };
        // drawn a couple of times as wide as the hole, for the chipping and smear round it
        let transform = decal_transform(point, normal, radius * 2.2, Vec3::ZERO, (radius * 1.5).max(0.02));
        let seed = self.rng.range(0.0, 100.0);
        self.push_splat(splat_base(transform, kind, seed, on));
    }

    /// A cut an edge leaves, running `along` and that long, `deep` m, going with whatever it's on.
    pub(crate) fn gash(&mut self, metal: bool, point: Vec3, normal: Vec3, along: Vec3, deep: f32, on: Option<(BodyHandle, Mat4)>) {
        let across = normal.cross(along).normalize_or_zero() * (deep * 1.6 + 0.003);
        let transform = Mat4::from_cols((along * 0.5).extend(0.0), (normal * 0.02).extend(0.0), across.extend(0.0), point.extend(1.0));
        let kind = if metal { DecalKind::Scratch } else { DecalKind::Gash };
        let seed = self.rng.range(0.0, 100.0);
        self.push_splat(splat_base(transform, kind, seed, on));
    }

    /// Sparks off metal.
    pub(crate) fn sparks(&mut self, point: Vec3, dir: Vec3, count: usize) {
        for _ in 0..count {
            if self.drops.len() >= MAX_DROPS {
                return;
            }
            let velocity = self.rng.cone((dir + Vec3::Y * 0.2).normalize_or(Vec3::Y), 1.0) * self.rng.range(3.0, 16.0);
            let radius = self.rng.range(0.0006, 0.0016);
            let life = self.rng.range(0.15, 0.5);
            self.drops.push(Drop { position: point, velocity, radius, life, kind: DropKind::Spark, color: Vec4::ONE, volume: 0.0, strand: None });
        }
    }

    pub(crate) fn tire_smoke(&mut self, point: Vec3, velocity: Vec3, amount: f32, dt: f32) {
        let count = (amount * 180.0 * dt).ceil() as usize;
        for _ in 0..count {
            if self.drops.len() >= MAX_DROPS {
                break;
            }
            if self.drops.len() >= MAX_DROPS {
                return;
            }
            let drift = velocity + self.rng.cone(Vec3::Y, 1.25) * self.rng.range(0.2, 1.0);
            let radius = self.rng.range(0.025, 0.07) * (0.7 + amount * 0.5);
            let life = self.rng.range(0.55, 1.15);
            self.drops.push(Drop { position: point, velocity: drift, radius, life, kind: DropKind::Dust, color: Vec4::new(0.22, 0.22, 0.23, 0.055), volume: 0.0, strand: None });
        }
    }

    pub(crate) fn tire_dust(&mut self, point: Vec3, velocity: Vec3, amount: f32, dt: f32) {
        let count = (amount * 100.0 * dt).ceil() as usize;
        for _ in 0..count {
            if self.drops.len() >= MAX_DROPS {
                return;
            }
            let drift = velocity * 0.35 + self.rng.cone((Vec3::Y + velocity.normalize_or_zero() * 0.2).normalize_or(Vec3::Y), 1.1) * self.rng.range(0.4, 2.0);
            let radius = self.rng.range(0.002, 0.007);
            self.drops.push(Drop { position: point, velocity: drift, radius, life: self.rng.range(0.45, 1.2), kind: DropKind::Grit, color: Vec4::new(0.30, 0.24, 0.16, 0.65), volume: 0.0, strand: None });
        }
    }

    pub(crate) fn skid(&mut self, point: Vec3, normal: Vec3, along: Vec3, size: Vec2, darkness: f32, earth: bool) {
        let along = (along - normal * along.dot(normal)).normalize_or_zero();
        if along == Vec3::ZERO || size.y <= 0.0 {
            return;
        }
        let across = normal.cross(along).normalize_or_zero();
        let transform = Mat4::from_cols(
            (along * size.y * 0.5).extend(0.0),
            (normal * 0.002).extend(0.0),
            (across * size.x * 0.5).extend(0.0),
            (point + normal * 0.003).extend(1.0),
        );
        if self.skids.len() >= self.max_skids {
            self.skids.pop_front();
        }
        let mut skid = splat_base(transform, DecalKind::Skid, earth as u8 as f32, None);
        skid.pool = darkness.clamp(0.0, 1.0);
        self.skids.push_back(skid);
    }

    /// Powder smoke out of a muzzle. `amount` is about 1 for a rifle and 8 for black powder.
    pub(crate) fn smoke(&mut self, point: Vec3, dir: Vec3, amount: f32) {
        for _ in 0..(3.0 * amount).ceil() as usize {
            if self.drops.len() >= MAX_DROPS {
                break;
            }
            let velocity = self.rng.cone(dir, 0.35) * self.rng.range(0.6, 4.0);
            let radius = self.rng.range(0.03, 0.09) * amount.sqrt().max(0.7);
            let life = self.rng.range(0.5, 1.4) * amount.sqrt().clamp(0.7, 2.0);
            self.drops.push(Drop { position: point, velocity, radius, life, kind: DropKind::Dust, color: Vec4::new(0.6, 0.6, 0.62, 0.07), volume: 0.0, strand: None });
        }
    }

    /// How many more of an effect's particles may be added now: what's wanted, less what's left of the frame's share
    /// and of the room.
    fn effect_room(&mut self, want: usize) -> usize {
        let n = want.min(MAX_DROPS.saturating_sub(self.drops.len())).min(MOST_EFFECT_PER_FRAME.saturating_sub(self.effects_this_frame));
        self.effects_this_frame += n;
        n
    }

    /// The flash of a gun going off, a starburst out of the muzzle along `dir`. `size` is about 1 for a rifle.
    pub(crate) fn muzzle_flash(&mut self, point: Vec3, dir: Vec3, size: f32) {
        for i in 0..self.effect_room(3) {
            let life = 0.035 + 0.012 * i as f32;
            let radius = 0.07 * size.sqrt() * (1.0 - 0.25 * i as f32);
            let velocity = dir * 20.0 * (i + 1) as f32;
            self.drops.push(Drop { position: point + dir * 0.03 * i as f32, velocity, radius, life, kind: DropKind::Flash, color: Vec4::new(1.0, 0.62, 0.22, 0.95), volume: life, strand: None });
        }
    }

    /// Wood torn out of a hit, thrown out of the face along `normal`: long thin bits that tumble to the floor.
    /// `amount` is about 1 for a plank splintering.
    pub(crate) fn splinters(&mut self, point: Vec3, normal: Vec3, color: Vec3, amount: f32) {
        for _ in 0..self.effect_room((24.0 * amount) as usize) {
            let velocity = self.rng.cone((normal + Vec3::Y * 0.2).normalize_or(Vec3::Y), 0.8) * self.rng.range(1.5, 7.0);
            let radius = self.rng.range(0.002, 0.005);
            let life = self.rng.range(0.8, 2.5);
            self.drops.push(Drop { position: point, velocity, radius, life, kind: DropKind::Splinter, color: (color * self.rng.range(0.8, 1.2)).extend(1.0), volume: 0.0, strand: None });
        }
    }

    /// A fireball of `charge` kg of TNT, which is about `charge`^(1/3) · 3 m across when it's grown, a shock ring, a dust
    /// ring along the ground and a column of smoke left standing. The scale is an estimate, from film of blasts.
    pub(crate) fn fireball(&mut self, center: Vec3, ground: Option<Vec3>, charge: f32) {
        let scale = charge.cbrt().clamp(0.3, 6.0);
        for _ in 0..self.effect_room((10.0 + 14.0 * scale) as usize) {
            let away = self.rng.unit_vector();
            let life = self.rng.range(0.5, 1.1) * scale.sqrt();
            let radius = self.rng.range(0.35, 0.7) * scale;
            self.drops.push(Drop { position: center + away * radius * 0.4, velocity: away * self.rng.range(1.5, 4.0) * scale, radius, life, kind: DropKind::Fire, color: Vec4::ONE, volume: life, strand: None });
        }
        for _ in 0..self.effect_room((8.0 + 10.0 * scale) as usize) {
            let away = (self.rng.unit_vector() + Vec3::Y * 0.8).normalize_or(Vec3::Y);
            let life = self.rng.range(3.5, 7.0) * scale.sqrt();
            let radius = self.rng.range(0.5, 1.0) * scale;
            self.drops.push(Drop { position: center + away * radius, velocity: away * self.rng.range(0.8, 2.5) * scale.sqrt(), radius, life, kind: DropKind::Smoke, color: Vec4::ONE, volume: life, strand: None });
        }
        let reach = 6.0 * scale;
        if self.effect_room(1) == 1 {
            self.drops.push(Drop { position: center, velocity: Vec3::ZERO, radius: reach, life: 0.45, kind: DropKind::Ring, color: Vec4::new(1.0, 0.7, 0.4, 0.9), volume: 0.45, strand: None });
        }
        if let Some(floor) = ground {
            let puffs = self.effect_room((14.0 + 6.0 * scale) as usize);
            for i in 0..puffs {
                let angle = (i as f32 + self.rng.f32()) / puffs as f32 * std::f32::consts::TAU;
                let out = Vec3::new(angle.cos(), 0.0, angle.sin());
                let life = self.rng.range(1.2, 2.4) * scale.sqrt();
                self.drops.push(Drop {
                    position: floor + out * scale * 0.5 + Vec3::Y * 0.1,
                    velocity: out * self.rng.range(5.0, 9.0) * scale.sqrt() + Vec3::Y * 0.4,
                    radius: self.rng.range(0.3, 0.55) * scale,
                    life,
                    kind: DropKind::Dust,
                    color: Vec4::new(0.52, 0.47, 0.4, 0.18),
                    volume: 0.0,
                    strand: None,
                });
            }
        }
    }

    /// How much blood is lying about on floors, walls and things, m³.
    #[cfg(test)]
    pub(crate) fn splats(&self) -> impl Iterator<Item = &Splat> {
        self.splats.iter()
    }

    pub fn spilt(&self) -> f32 {
        self.splats.iter().map(|s| s.pool + s.soaked + s.held + s.run).sum()
    }

    /// The middle of every mark of blood that lies on a floor, and how much there is in it, m³. What's been smeared along counts for
    /// a little.
    pub(crate) fn lying(&self) -> impl Iterator<Item = (Vec3, f32)> + '_ {
        const SMEAR: f32 = 8.0e-6;
        let flat = |s: &&Splat| s.kind == DecalKind::Blood && s.on.is_none() && s.transform.y_axis.truncate().normalize_or_zero().y.abs() > 0.7;
        self.splats.iter().filter(flat).map(|s| (s.transform.w_axis.truncate(), s.pool + s.soaked + s.held + if matches!(s.form, Form::Streak { .. }) { SMEAR } else { 0.0 }))
    }

    /// Wipes up blood within `reach` of `at`: `share` of what's standing there, and the marks it leaves once there's next to none.
    /// Says whether there was any.
    pub fn wipe(&mut self, at: Vec3, reach: f32, share: f32) -> bool {
        const NONE_TO_SPEAK_OF: f32 = 4.0e-7;
        let mut any = false;
        self.splats.retain_mut(|s| {
            let middle = s.transform.w_axis.truncate();
            let long = |axis: glam::Vec4| 0.5 * axis.truncate().length();
            let wide = if s.pool > 0.0 { pool_radius(s.pool, s.stay) } else { long(s.transform.x_axis).max(long(s.transform.z_axis)) };
            if s.kind != DecalKind::Blood || middle.distance_squared(at) > (reach + 0.7 * wide).powi(2) {
                return true;
            }
            any = true;
            for held in [&mut s.pool, &mut s.soaked, &mut s.held, &mut s.run] {
                *held *= 1.0 - share;
            }
            if s.pool > NONE_TO_SPEAK_OF {
                let up = s.transform.y_axis.truncate().normalize_or(Vec3::Y);
                s.lay_pool(middle, up);
                return true;
            }
            false
        });
        if any {
            // filed by where they were
            self.near = None;
        }
        any
    }

    /// Whether there's blood on the ground at `point`.
    pub(crate) fn bloody_at(&self, point: Vec3) -> bool {
        // no further from its middle than the corner of its box, which is all but a few of them told at a glance
        let near = |t: &Mat4| {
            let corner = t.x_axis.truncate().length_squared() + t.y_axis.truncate().length_squared() + t.z_axis.truncate().length_squared();
            t.w_axis.truncate().distance_squared(point) < corner
        };
        self.splats.iter().any(|s| s.kind == DecalKind::Blood && near(&s.transform) && s.transform.inverse().transform_point3(point).abs().max_element() < 0.8)
    }

    fn push_splat(&mut self, splat: Splat) {
        if self.splats.len() >= self.max_splats {
            // The least of the oldest blood goes first, so a steady bleed's spatter doesn't wipe out the pools, big splashes and
            // bullet marks made before it. A tenth of it goes at once: finding the least takes going through the lot, and one
            // at a time that was done for every drop that landed, a tenth of a second and more of it a frame in a massacre.
            let area = |s: &Splat| s.transform.x_axis.truncate().length() * s.transform.z_axis.truncate().length();
            let blood = self.splats.iter().enumerate().filter(|(_, s)| s.kind == DecalKind::Blood && s.pool <= 0.0);
            let mut least: Vec<(f32, usize)> = blood.take(self.max_splats / 2 + 1).map(|(i, s)| (area(s), i)).collect();
            least.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            least.truncate((self.max_splats / 10).max(1));
            let mut going = vec![false; self.splats.len()];
            least.iter().for_each(|l| going[l.1] = true);
            // nothing but pools and marks: the oldest of those, then
            going[0] |= least.is_empty();
            let mut stays = going.iter().map(|going| !going);
            self.splats.retain(|_| stays.next().unwrap());
            // it's out of date already if pools have run together since
            self.near = self.near.take().filter(|near| near.cubes.len() == going.len());
            if let Some(near) = &mut self.near {
                near.forget(&going);
            }
        }
        if let Some(near) = &mut self.near {
            near.add(&splat);
        }
        self.splats.push_back(splat);
    }

    /// Goes over the marks of blood that have some of themselves within a grid's cube of `point`, newest first.
    fn marks_near(&mut self, point: Vec3) -> impl Iterator<Item = usize> + '_ {
        let splats = &self.splats;
        let near = self.near.get_or_insert_with(|| {
            let mut near = Near { cubes: Vec::with_capacity(splats.len()), blocks: Vec::new(), any: [0; ANY] };
            splats.iter().for_each(|s| near.add(s));
            near
        });
        near.round(point)
    }

    pub fn clear(&mut self) {
        self.drops.clear();
        self.splats.clear();
        self.near = None;
        self.skids.clear();
        self.bleeders.clear();
    }

    /// `seconds` go by at once: what lies on things clots and dries as long, wounds go on clamping and clotting, and
    /// what was in the air has come down if it would have by then (nothing flies more than a few seconds).
    pub(crate) fn skip(&mut self, seconds: f32) {
        self.drops.retain_mut(|d| {
            d.life -= seconds;
            d.life > 0.0
        });
        for s in &mut self.splats {
            s.age += seconds;
        }
        for b in &mut self.bleeders {
            b.time += seconds;
        }
        self.bleeders.retain(|b| b.time <= b.bleed.duration);
    }

    pub fn update(&mut self, world: &World, objects: &Arena<Object>, dt: f32) {
        self.tick = self.tick.wrapping_add(1);
        self.effects_this_frame = 0;
        for splat in &mut self.splats {
            splat.age += dt;
        }

        let gravity = world.gravity;
        let mut landed = Vec::new();
        let mut stains = Vec::new();
        let mut thrown: Vec<Drop> = Vec::new();
        // how far each that's still about goes this step, and whether it may meet something on the way
        let mut steps: Vec<Option<Vec3>> = Vec::with_capacity(self.drops.len());
        let rng = &mut self.rng;
        self.drops.retain_mut(|d| {
            d.life -= dt;
            if d.life <= 0.0 {
                return false;
            }
            if d.strand.is_some_and(|s| 6.0 - d.life > s.holds) {
                // the column lets go of it, and it's thrown off its line by what was churning in it (an estimate: a twentieth of
                // its speed either way), with a speck or two from the neck that parted
                d.strand = None;
                let speed = d.velocity.length();
                d.velocity += rng.unit_vector() * speed * 0.05;
                if rng.f32() < 0.6 {
                    let radius = d.radius * rng.range(0.15, 0.4);
                    thrown.push(Drop { velocity: d.velocity + rng.unit_vector() * speed * 0.09, radius, volume: 4.19 * radius.powi(3), ..*d });
                }
            }
            match d.kind {
                DropKind::Fire | DropKind::Smoke => {
                    // hot gas climbs, and slows against the air round it
                    d.velocity *= 1.0 - (1.5 * dt).min(1.0);
                    d.velocity.y += if d.kind == DropKind::Fire { 3.5 } else { 1.2 } * dt;
                    d.position += d.velocity * dt;
                    steps.push(None);
                    return true;
                }
                DropKind::Flash | DropKind::Ring => {
                    d.position += d.velocity * dt;
                    steps.push(None);
                    return true;
                }
                _ => {}
            }
            if matches!(d.kind, DropKind::Mist | DropKind::Dust) {
                d.velocity *= 1.0 - (4.0 * dt).min(1.0);
                d.velocity += gravity * 0.05 * dt;
                d.position += d.velocity * dt;
                steps.push(None);
                return true;
            }

            let was = d.velocity;
            d.velocity += gravity * dt;
            // quadratic drag on a small sphere: a = 3·ρair·Cd·v² / (8·ρdrop·r), Cd about 0.47
            if d.kind == DropKind::Spark {
                let step = d.velocity * dt;
                let len = step.length();
                if len > 1e-6 {
                    if let Some(hit) = world.raycast_filtered(d.position, step / len, len, |_, b| !b.is_dynamic() || b.is_sleeping()) {
                        d.position = hit.point + hit.normal * 0.001;
                        d.velocity = (d.velocity - hit.normal * (2.0 * d.velocity.dot(hit.normal))) * 0.38;
                        d.life *= 0.55;
                        if d.velocity.length_squared() < 1.0 {
                            return false;
                        }
                    } else {
                        d.position += step;
                    }
                }
                steps.push(None);
                return true;
            }
            let density = match d.kind {
                DropKind::Glass | DropKind::Grit => 2500.0,
                DropKind::Splinter => 600.0,
                _ => 1060.0,
            };
            let slowing = 3.0 * world.air_density * 0.47 * d.velocity.length() / (8.0 * density * d.radius);
            d.velocity *= 1.0 - (slowing * dt).min(1.0);
            // by its speed at the start and end of the step: a drop falls ½gt², and moved by its speed at the end it
            // fell another ½g·dt² each frame, which stepped a stream down from each frame's length of it to the next
            steps.push(Some((was + d.velocity) * (0.5 * dt)));
            true
        });
        // there can be thousands of them, each looking where it's going, which changes nothing
        let hits: Vec<Option<RayHit>> = self
            .drops
            .par_iter()
            .zip(&steps)
            .with_min_len(24)
            .map(|(d, step)| {
                let step = (*step)?;
                let len = step.length();
                if len <= 1e-6 {
                    return None;
                }
                // blood landing on something moving stains it rather than leaving a decal, which
                // wouldn't follow it; a drop just out of a wound hasn't left the body it came from
                let airborne = d.kind == DropKind::Blood && d.life < 5.9;
                let leaving = d.kind == DropKind::Blood && !airborne;
                // someone standing still is asleep too, and what they bleed has to get clear of them all the same
                let hits = |_: BodyHandle, b: &Body| !b.is_dynamic() || (b.is_sleeping() && !leaving) || airborne;
                world.raycast_filtered(d.position, step / len, len, hits)
            })
            .collect();
        let mut gone_to = steps.into_iter().zip(hits);
        self.drops.retain_mut(|d| {
            let (step, hit) = gone_to.next().expect("one for each drop");
            if let Some(hit) = hit {
                // someone lying still is asleep to the solver but still has to be stained: a decal left on them
                // stays where it was when they move, sticking out of them
                match world.body(hit.body).filter(|b| b.is_dynamic() && (!b.is_sleeping() || on_flesh(objects, hit.body, b))) {
                    Some(body) if d.kind == DropKind::Blood => stains.push((hit.body, body.to_local(hit.point), d.radius, d.volume)),
                    None if d.kind == DropKind::Blood => landed.push((hit.body, hit.point, hit.normal, d.radius, d.velocity, d.volume)),
                    _ => {}
                }
                return false;
            }
            d.position += step.unwrap_or_default();
            true
        });

        thrown.truncate(MAX_DROPS.saturating_sub(self.drops.len()));
        self.drops.extend(thrown);
        // what leaves a wound this step is put where it has got to by the end of it, so it isn't moved again above
        self.update_bleeders(world, dt);
        self.stains.extend(stains);
        for (body, point, normal, radius, velocity, volume) in landed {
            self.land(world, objects, body, point, normal, radius, velocity, volume);
        }
        self.run_down(world, objects, dt);
        self.update_pools(world, objects, dt);
        self.near = None;
    }

    /// Blood a wall's stains couldn't hold runs down from them, leaving a track, and pools where it meets a floor.
    fn run_down(&mut self, world: &World, objects: &Arena<Object>, dt: f32) {
        let tick = self.tick;
        let mut reached = Vec::new();
        for (i, s) in self.splats.iter_mut().enumerate() {
            if s.run <= 0.0 {
                continue;
            }
            if let Some((floor, at)) = s.foot {
                reached.push((floor, at, std::mem::take(&mut s.run)));
                continue;
            }
            let (top, out) = (s.transform.w_axis.truncate(), s.transform.y_axis.truncate().normalize_or(Vec3::Y));
            let down = (world.gravity - out * world.gravity.dot(out)).normalize_or_zero();
            // Estimate: a film runs faster the deeper it is, so a single drop's creeps at a few centimeters a second
            // and a gout's goes at half a meter
            let speed = (0.03 + 0.5 * s.run / 2e-7).min(0.6);
            let step = (speed * dt).min(s.run / TRACK);
            // the floor is looked for every few frames, a little further on than the run gets in that time
            if (i as u32 + tick).is_multiple_of(SAMPLE_STRIDE) {
                let reach = step * SAMPLE_STRIDE as f32 + 0.012;
                if let Some(hit) = world.raycast_filtered(top + down * s.ran + out * 0.01, down, reach, |_, b| !b.is_dynamic()).filter(|hit| hit.normal.y > 0.7) {
                    s.ran += hit.distance;
                    s.foot = Some((hit.body, hit.point + out * 0.02));
                    continue;
                }
            }
            s.ran += step;
            s.run -= step * TRACK;
        }
        for (floor, at, volume) in reached {
            self.land(world, objects, floor, at, Vec3::Y, 0.002, Vec3::NEG_Y * 0.3, volume);
        }
    }

    /// A drop of blood landing. On a floor it pools, beads on gloss/glass, or soaks into porous
    /// wood, carpet, fabric and soil; anywhere else it leaves an angled impact stain.
    #[allow(clippy::too_many_arguments)]
    fn land(&mut self, world: &World, objects: &Arena<Object>, body: BodyHandle, point: Vec3, normal: Vec3, radius: f32, velocity: Vec3, volume: f32) {
        let (stay, grain) = surface_of(world, objects, body, normal);
        let floor = normal.y > 0.7;
        let marks: Vec<usize> = self.marks_near(point).collect();
        if floor && stay.soaks() {
            let stretch: f32 = if stay == Stay::SoakGrain { 1.75 } else { 1.15 };
            let soaking = marks.into_iter().find(|&i| {
                let s = &self.splats[i];
                let at = s.transform.w_axis.truncate();
                let reach = s.transform.x_axis.truncate().length().max(s.transform.z_axis.truncate().length()) * 0.5;
                s.soaked > 0.0 && s.stay == stay && (at.y - point.y).abs() < 0.05 && at.distance(point) < reach + 0.03
            });
            if let Some(i) = soaking {
                let stain = &mut self.splats[i];
                let prev = stain.soaked;
                stain.soaked += volume;
                stain.age *= prev / stain.soaked;
                let (at, up, along) = (stain.transform.w_axis.truncate(), stain.transform.y_axis.truncate(), stain.transform.x_axis.truncate());
                let size = soak_radius(stain.soaked) * 2.0;
                stain.stretch = stretch;
                stain.transform = oriented_transform(at, up, along, size * stretch.sqrt(), size / stretch.sqrt(), THICK);
                return;
            }
            let along = grain.unwrap_or_else(|| normal.any_orthonormal_vector());
            let vol = volume.max(1e-12);
            let size = (soak_radius(vol) * 2.0).max(radius * 3.0);
            let mut stain = splat_base(oriented_transform(point + normal * 0.01, normal, along, size * stretch.sqrt(), size / stretch.sqrt(), THICK), DecalKind::Blood, self.rng.range(0.0, 100.0), None);
            stain.soaked = vol;
            stain.stay = stay;
            stain.stretch = stretch;
            self.push_splat(stain);
            return;
        }
        if floor {
            // what falls on a pool goes into the piece of it that's nearest, and on a stain makes a pool of the two
            let mut struck = None;
            let mut nearest = f32::MAX;
            for i in marks.iter().copied() {
                let s = &self.splats[i];
                if (s.pool <= 0.0 && s.held <= 0.0) || s.stay != stay || s.transform.y_axis.truncate().normalize_or_zero().y < 0.67 {
                    continue;
                }
                // a mark is kept a centimeter off what it's on
                let off = s.transform.w_axis.truncate() - s.transform.y_axis.truncate().normalize_or_zero() * 0.01 - point;
                let reach = if s.pool > 0.0 { pool_radius(s.pool, stay) + 0.012 } else { s.transform.z_axis.truncate().length() * 0.45 };
                // a piece of a pool sooner than a stain
                let away = off.length() + if s.pool > 0.0 { 0.0 } else { 1.0 };
                if off.y.abs() < 0.05 && off.length() < reach && away < nearest {
                    (struck, nearest) = (Some(i), away);
                }
            }
            if let Some(i) = struck {
                if self.splats[i].pool > 0.0 {
                    self.pour_in(i, volume);
                    return;
                }
                // the stain stays as it struck, spines and all, with the pool lying on it
                let at = self.splats[i].transform.w_axis.truncate();
                let mut pool = splat_base(Mat4::IDENTITY, DecalKind::Blood, self.rng.range(0.0, 100.0), None);
                pool.pool = volume + std::mem::replace(&mut self.splats[i].held, 1e-12);
                (pool.stay, pool.settled) = (stay, false);
                let size = pool_radius(pool.pool, stay) * 2.0;
                pool.transform = oriented_transform(at.lerp(point + normal * 0.01, 0.5), normal, normal.any_orthonormal_vector(), size, size, THICK);
                self.push_splat(pool);
                return;
            }
        }
        let speed = velocity.length().max(1e-3);
        // a stain's width over its length is the sine of the angle the drop struck at (NIST/OSAC 2024-S-0021);
        // under about ten degrees it only skims
        let sin = (velocity.dot(normal).abs() / speed).clamp(0.17, 1.0);
        let bead_scale = if stay == Stay::Bead { 0.7 } else { 1.0 };
        let width = 2.0 * radius * spread(radius, speed * sin) * bead_scale;
        if !floor {
            // what strikes inside a stain that's still wet joins it: the stain swells a little and the rest runs down.
            // Where the stream is sweeping fast its drops land clear of each other and each leaves its own.
            let wet = marks.into_iter().find(|&i| {
                let s = &self.splats[i];
                // near enough for their edges to meet; a speck close by is one of those the stain's drawn throwing off
                let speck = if radius < 1e-3 { 0.015 } else { 0.0 };
                let reach = (s.transform.z_axis.truncate().length() + width) * 0.5 + speck;
                let at = s.transform.w_axis.truncate() - normal * 0.01;
                s.held > 0.0 && s.age < 30.0 && s.transform.y_axis.truncate().normalize_or_zero().dot(normal) > 0.8 && at.distance_squared(point) < reach * reach
            });
            if let Some(i) = wet {
                let stain = &mut self.splats[i];
                let grow = (0.025 / stain.transform.z_axis.truncate().length()).clamp(1.0, 1.04);
                stain.transform.x_axis *= grow;
                stain.transform.z_axis *= grow;
                stain.age = 0.0;
                if normal.y.abs() < 0.5 && !stay.soaks() {
                    stain.run += volume;
                }
                return;
            }
        }
        let mut along = (velocity - normal * velocity.dot(normal)).normalize_or_zero();
        if stay == Stay::SoakGrain && sin > 0.95 {
            along = grain.unwrap_or(along);
        }
        // the stain is the middle half of its box, which leaves room round it for what it throws out
        let mut splat = splat_base(oriented_transform(point + normal * 0.01, normal, along, width / sin, width, THICK), DecalKind::Blood, self.rng.range(0.0, 100.0), None);
        splat.stay = stay;
        // the harder it strikes for its size the more spines round its rim: N = 1.14·√We (Hulse-Smith,
        // Mehdizadeh and Chandra 2005, J. Forensic Sci. 50:54)
        let weber = DENSITY * (speed * sin).powi(2) * 2.0 * radius / TENSION;
        splat.form = Form::Stain { spines: 1.14 * weber.sqrt(), skim: 1.0 - sin };
        splat.held = volume.max(1e-12);
        if !floor && normal.y.abs() < 0.5 && !stay.soaks() {
            let holds = std::f32::consts::FRAC_PI_4 * width * width / sin * FILM;
            splat.run = (volume - holds).max(0.0);
            splat.held = volume.min(holds);
        }
        self.push_splat(splat);
    }

    /// More blood into the `i`th mark, a piece of a pool. More than a piece holds and it's two, side by side, which push the
    /// rest of the pool out round them.
    fn pour_in(&mut self, i: usize, volume: f32) {
        let turn = self.rng.f32() * std::f32::consts::TAU;
        let piece = &mut self.splats[i];
        let prev = piece.pool;
        piece.pool += volume;
        piece.age *= prev / piece.pool;
        (piece.settled, piece.still) = (false, 0);
        let mut more = None;
        if piece.pool > PIECE {
            // never twice as big as each other, or the pool would be a honeycomb
            let share = 0.4 + 0.2 * (turn * 7.3).fract();
            let mut other = Splat { pool: piece.pool * share, seed: piece.seed + 1.7, ..*piece };
            piece.pool -= other.pool;
            let up = piece.transform.y_axis.truncate().normalize_or(Vec3::Y);
            let across = up.any_orthonormal_vector();
            let off = (across * turn.cos() + up.cross(across) * turn.sin()) * pool_radius(other.pool, other.stay) * 0.6;
            other.lay_pool(piece.transform.w_axis.truncate() + off, up);
            more = Some(other);
        }
        piece.lay_pool(piece.transform.w_axis.truncate(), piece.transform.y_axis.truncate());
        if let Some(other) = more {
            self.push_splat(other);
        }
    }

    /// Pools lie as deep as surface tension holds them, so what's poured into one pushes its pieces apart and its edge
    /// outward; on a slope they run down it for as long as they're liquid; and where two meet they're one.
    fn update_pools(&mut self, world: &World, objects: &Arena<Object>, dt: f32) {
        /// How many pieces still running are moved on in a frame. When there are more they take turns, each going as much
        /// further in its own: a dozen people bled out over one floor took 3 ms of every frame.
        const MOVED: usize = 600;
        let mut pieces: Vec<usize> = Vec::new();
        let mut moving = 0;
        for (i, s) in self.splats.iter_mut().enumerate() {
            if s.pool > 0.0 && s.on.is_none() {
                s.settled |= s.age >= clot_time(s.pool);
                moving += usize::from(!s.settled);
                pieces.push(i);
            }
        }
        if moving == 0 {
            return;
        }
        let turns = moving.div_ceil(MOVED).min(4);
        let (dt, turn) = (dt * turns as f32, self.tick as usize % turns);
        // each piece in the square of the floor it's in, twice as wide as the biggest is across the middle of
        const SQUARE: f32 = 0.09;
        let square = |at: Vec3| IVec3::new((at.x / SQUARE).floor() as i32, 0, (at.z / SQUARE).floor() as i32);
        // chained by a hash of the square, each to the next on after it: a list to each square was most of what this took
        const SQUARES: usize = 4096;
        const MOST_PRESSING: u32 = 24;
        const NONE: u32 = u32::MAX;
        let slot = |at: IVec3| (at.x.wrapping_mul(73_856_093) ^ at.z.wrapping_mul(83_492_791)) as u32 as usize >> 7 & (SQUARES - 1);
        let lies: Vec<(usize, IVec3)> = pieces.iter().map(|&i| self.splats[i].transform.w_axis.truncate()).zip(&pieces).map(|(at, &i)| (i, square(at))).collect();
        let (mut first, mut after) = (vec![NONE; SQUARES], vec![NONE; lies.len()]);
        for (k, (_, at)) in lies.iter().enumerate().rev() {
            after[k] = std::mem::replace(&mut first[slot(*at)], k as u32);
        }
        let mut trails: Vec<(Vec3, Vec3, Vec3, f32, Stay)> = Vec::new();
        let mut gone: Vec<usize> = Vec::new();
        let mut woken: Vec<usize> = Vec::new();
        let mut feeling = 0;
        let start = self.tick as usize % pieces.len();
        for k in 0..pieces.len() {
            let i = pieces[(start + k) % pieces.len()];
            let s = self.splats[i];
            if s.settled || s.pool <= 0.0 || i % turns != turn {
                continue;
            }
            let (mut pos, mut up) = (s.transform.w_axis.truncate(), s.transform.y_axis.truncate().normalize_or(Vec3::Y));
            let mut r = pool_radius(s.pool, s.stay);
            // the pieces round it press on it as far as they overlap: packed as close as they go with none left over, discs lie
            // 1.9 of their radii apart
            let mut push = Vec3::ZERO;
            let here = square(pos);
            let mut pressing = 0;
            for off in 0..9 {
                let square = here + IVec3::new(off % 3 - 1, 0, off / 3 - 1);
                let mut next = first[slot(square)];
                // Packed, a piece has half a dozen round it. Thousands bled into one place in a moment all press on each other,
                // and going over every pair of those took a fifth of a second a frame.
                while next != NONE && pressing < MOST_PRESSING {
                    let (j, on) = lies[next as usize];
                    next = after[next as usize];
                    if on != square || j == i {
                        continue;
                    }
                    let Splat { pool, stay, age, settled, .. } = self.splats[j];
                    let away = pos - self.splats[j].transform.w_axis.truncate();
                    if pool <= 0.0 || stay != s.stay || away.y.abs() > 0.03 {
                        continue;
                    }
                    let (flat, apart) = (away.with_y(0.0), 0.95 * (r + pool_radius(pool, stay)));
                    let gap = flat.length();
                    if gap >= apart {
                        continue;
                    }
                    pressing += 1;
                    if gap < apart * 0.5 && s.pool + pool < 0.7 * PIECE {
                        // two little ones run into one
                        let taken = &mut self.splats[i];
                        taken.age = (taken.age * taken.pool + age * pool) / (taken.pool + pool);
                        taken.pool += pool;
                        taken.still = 0;
                        self.splats[j].pool = 0.0;
                        gone.push(j);
                        r = pool_radius(self.splats[i].pool, s.stay);
                        continue;
                    }
                    let way = flat.try_normalize().unwrap_or_else(|| Vec3::new((i as f32).cos(), 0.0, (i as f32).sin()));
                    push += way * (apart - gap) * 0.5;
                    if settled && apart - gap > 0.002 {
                        woken.push(j);
                    }
                }
            }
            let clot = clot_time(s.pool);
            let liquid = (1.0 - s.age / clot).clamp(0.0, 1.0);
            let mobility = liquid * liquid;
            // blood gives way to it over a tenth of a second or so, an estimate
            let mut step = push * (1.0 - (-dt / 0.12).exp()) * liquid.sqrt();
            let (mut slope, mut wall, mut felt, mut stay) = (s.slope, s.wall, s.felt, s.stay);
            let feels = s.felt.distance_squared(pos) > FEELS_EVERY * FEELS_EVERY;
            if feels {
                if feeling >= MOST_FEELING {
                    continue;
                }
                feeling += 1;
                let Some((snapped, normal, falls, hit_body)) = sample_ground(world, objects, pos, up, r) else {
                    self.splats[i].settled = true;
                    continue;
                };
                (pos, up, slope, felt) = (snapped, normal, falls, snapped);
                let (new_stay, grain) = surface_of(world, objects, hit_body, up);
                let s = &mut self.splats[i];
                if new_stay.soaks() {
                    (s.stay, s.soaked, s.pool, s.settled) = (new_stay, s.pool, 0.0, true);
                    s.stretch = if new_stay == Stay::SoakGrain { 1.75 } else { 1.15 };
                    let size = soak_radius(s.soaked) * 2.0;
                    let along = grain.unwrap_or_else(|| if s.flow.length_squared() > 1e-6 { s.flow } else { up.any_orthonormal_vector() });
                    s.transform = oriented_transform(pos, up, along, size * s.stretch.sqrt(), size / s.stretch.sqrt(), THICK);
                    continue;
                }
                stay = new_stay;
                r = pool_radius(s.pool, stay);
                // a wall it's nearly at, whichever way it's going
                let toward = (step + slope).with_y(0.0).normalize_or_zero();
                let solid = |handle: BodyHandle, b: &Body| !b.is_dynamic() || (b.is_sleeping() && !on_flesh(objects, handle, b));
                wall = if toward == Vec3::ZERO { Vec3::ZERO } else {
                    world.raycast_filtered(pos + up * 0.02, toward, r * 0.6 + FEELS_EVERY, solid).filter(|hit| hit.normal.y < 0.7).map_or(Vec3::ZERO, |hit| hit.normal.with_y(0.0).normalize_or_zero())
                };
            }
            // Estimate: surface tension holds thin films on shallow slopes (< ~0.9 deg, or ~2.3 deg on gloss/glass).
            let steep = slope.length();
            let min_slope = if stay == Stay::Bead { 0.04 } else { 0.015 };
            let mut runs = Vec3::ZERO;
            if steep > min_slope && mobility > 0.01 {
                // Estimate: deeper pools overcome viscosity faster; speed scales with excess slope.
                let deep = (s.pool / 2e-6).powf(0.25).clamp(0.35, 1.6) * if stay == Stay::Bead { 0.7 } else { 1.0 };
                runs = slope / steep * (steep - min_slope) * 1.6 * deep * mobility;
                step += runs * dt;
            }
            for v in [&mut step, &mut runs] {
                *v -= wall * v.dot(wall).min(0.0);
            }
            pos += step.reject_from(up).clamp_length_max(0.02);
            let speed = runs.length();
            let s = &mut self.splats[i];
            (s.slope, s.wall, s.felt, s.stay) = (slope, wall, felt, stay);
            if speed > 1e-3 {
                let dir = runs / speed;
                s.flow = s.flow.lerp(dir, (8.0 * dt).min(1.0)).normalize_or(dir);
                s.trail += speed * dt;
                if s.trail >= r.max(0.03) {
                    trails.push((pos - dir * r.min(0.06), up, dir, r * 0.5, stay));
                    s.trail = 0.0;
                }
            }
            let target = 1.0 + (speed * 6.0).min(2.2);
            s.stretch += (target - s.stretch) * (4.0 * dt).min(1.0);
            // a twentieth of a millimetre a frame is as good as still
            s.still = if step.length_squared() < 5e-5 * 5e-5 && !feels { s.still + 1 } else { 0 };
            s.settled = s.still >= 12;
            s.lay_pool(pos, up);
        }
        for j in woken {
            let s = &mut self.splats[j];
            if s.age < clot_time(s.pool) {
                (s.settled, s.still) = (false, 0);
            }
        }
        gone.sort_unstable();
        for j in gone.into_iter().rev() {
            self.splats.remove(j);
        }
        for (at, up, dir, width, stay) in trails {
            let close = self.splats.iter().rev().take(48).any(|o| o.kind == DecalKind::Blood && o.pool <= 0.0 && o.transform.w_axis.truncate().distance_squared(at) < 0.02 * 0.02);
            if !close {
                let mut trail = splat_base(oriented_transform(at, up, dir, 0.09, (width * 2.0).max(0.02), THICK), DecalKind::Blood, self.rng.range(0.0, 100.0), None);
                trail.stay = stay;
                self.push_splat(trail);
            }
        }
    }

    fn update_bleeders(&mut self, world: &World, dt: f32) {
        let mut spawns = Vec::new();
        let (pulses, pressed) = (&self.pulses, &self.pressed);
        self.bleeders.retain_mut(|b| {
            let Some(body) = world.body(b.body) else { return false };
            let origin = body.to_world(b.point);
            // blood leaves with the wound's way and speed as they've been lately, not with every twitch of the body
            // under it, which would put a corner in the column each time (the tenth of a second is an estimate)
            let follow = if b.time > 0.0 { 1.0 - (-dt / 0.1).exp() } else { 1.0 };
            b.aim = b.aim.lerp(body.rotation * b.dir, follow).normalize_or(body.rotation * b.dir);
            b.drift = b.drift.lerp(body.velocity_at(origin), follow);
            let (dir, carried) = (b.aim, b.drift);
            b.time += dt;
            if b.time > b.bleed.duration {
                return false;
            }
            let own = b.person.and_then(|p| pulses.get(p).copied());
            let pulse = own.unwrap_or(Pulse { heart: origin.y, ..Pulse::RESTING });
            let held = b.person.and_then(|p| *pressed.get(p)?).filter(|(at, _)| at.distance(origin) < 0.08).map_or(0.0, |(_, held)| held);
            // as much as the person is counted as losing (`Vitals::flow`), leaving as fast as the pressure where the
            // wound is drives it: an artery's in time with the heart, a vein's by how far under the heart it is
            let amount = b.bleed.open(b.time) * (pulse.pressure / 93.0).max(0.0).sqrt() * (1.0 - held);
            let below = pulse.heart - origin.y;
            let (surge, speed) = if b.bleed.pulsing {
                // The cut end gives with each beat, so much more comes at the peak than the pressure alone would send, and it
                // falls back between beats to a dribble: that throws a separate arc for each. The wave's a third of a beat
                // at its peak on average, so what comes over a whole one is what's lost. The dribble's an estimate.
                let wave = if pulse.beating && own.is_some() { pulse_wave(pulse.phase) } else { 0.36 };
                (0.2 + 2.2 * wave, (pulse.arterial(below) / SYSTOLIC).sqrt() * (0.5 + 0.5 * wave.sqrt()))
            } else {
                let push = (pulse.venous(below) / VENOUS).sqrt().min(3.0);
                (push.min(1.5), push)
            };
            // what wells up and runs instead isn't thrown as well
            let thrown = 1.0 - b.bleed.welling() / b.bleed.flow.max(1e-6);
            b.pending += b.bleed.rate * surge * amount * dt;
            b.owed += b.bleed.flow * 1e-6 * amount * thrown * if b.bleed.pulsing { surge } else { 1.0 } * dt;
            let mut count = b.pending as usize;
            b.pending -= count as f32;
            let speed = b.bleed.speed * speed * (1.0 - held);
            // it leaves as a column as thick as carries what's coming at the speed it's driven: the flow over the speed is
            // its cross-section. Under a tenth of a milliliter a second it only drips.
            let coming = b.bleed.flow * 1e-6 * amount * surge * thrown;
            let before = (b.column > 0.0).then_some((b.mouth, b.out));
            b.mouth = origin;
            b.column = if b.bleed.streams() && coming > 1e-7 { (coming / (std::f32::consts::PI * speed.max(0.3))).sqrt().clamp(2e-4, 3.5e-3) } else { 0.0 };
            // a point of the column leaves every step, so it's unbroken back to the wound, and no drop of it has more in it
            // than holds together
            if b.column > 0.0 {
                count = count.max(1).max((b.owed / 1.1e-7) as usize);
            } else if !b.bleed.streams() {
                count = 0;
            }
            if count > 0 {
                // the cut end shivers with the flow through it, so the column wavers a little, and each beat's thrust
                // throws it aside: what a beat leaves on a wall is a slanted arc, not the same upright line every time
                // (both are estimates)
                let sway = |rate: f32| (b.time * rate + b.id as f32 * 1.7).sin() * 0.03;
                let side = dir.cross(Vec3::Y).normalize_or(dir.any_orthonormal_vector());
                let swung = if b.bleed.pulsing { 0.06 * (surge - 1.0) } else { 0.0 };
                let dir = if b.column > 0.0 { (dir + side * (sway(9.0) + sway(23.0) * 0.6 + swung) + dir.cross(side) * (sway(6.3) + sway(31.0) * 0.6)).normalize() } else { dir };
                let color = blood_color(b.bleed.pulsing, pulse.saturation);
                let stream = (b.column > 0.0).then_some((b.id, b.sent, b.column));
                b.out = dir * speed + carried;
                let fringe = if b.bleed.pulsing { 18.0 * surge * (coming / 1e-5).min(2.0) * dt } else { 0.0 };
                spawns.push(Gush { origin, dir, carried, count, speed, volume: b.owed / count as f32, color, stream, before, fringe });
                b.sent += count as u32;
                b.owed = 0.0;
            }
            true
        });
        for gush in spawns {
            if gush.stream.is_some() {
                self.jet(&gush, world.gravity, dt);
                let fine = gush.fringe as usize + (self.rng.f32() < gush.fringe.fract()) as usize;
                self.fringe(&gush, fine);
                continue;
            }
            let start = self.drops.len();
            self.spray(gush.origin, gush.dir, gush.count, gush.speed, 0.25);
            for d in &mut self.drops[start..] {
                d.velocity += gush.carried;
                d.volume = d.volume.max(gush.volume);
                d.color = gush.color;
                // they left one after another through the step, not all at its end
                let ago = self.rng.f32() * dt;
                d.position += d.velocity * ago + world.gravity * (0.5 * ago * ago);
                d.velocity += world.gravity * ago;
            }
        }
    }

    pub fn particles(&self) -> Vec<Particle> {
        let mut particles: Vec<Particle> = self
            .drops
            .iter()
            // a point of a column that hasn't broken up yet is drawn as part of the column, below
            .filter(|d| d.strand.is_none())
            .map(|d| match d.kind {
                DropKind::Mist => Particle {
                    position: d.position,
                    radius: d.radius * (1.6 - d.life),
                    velocity: d.velocity,
                    softness: 7.75,
                    // its size is its own, so it does to tell it from the rest
                    color: Vec4::new((d.radius * 1000.0).fract(), 0.0, 0.0, 0.22 * d.life.min(1.0)),
                },
                // dust spreads and thins out as it hangs
                DropKind::Dust => Particle {
                    position: d.position,
                    radius: d.radius * (2.5 - d.life * 0.5),
                    velocity: d.velocity,
                    softness: 1.0,
                    color: Vec4::new(d.color.x, d.color.y, d.color.z, d.color.w * (d.life * 0.5).min(1.0)),
                },
                DropKind::Spark => {
                    let heat = (d.life / 0.5).clamp(0.0, 1.0);
                    Particle {
                        position: d.position,
                        radius: d.radius,
                        velocity: d.velocity,
                        softness: 0.0,
                        color: Vec4::new(0.3 + heat * 9.0, 0.02 + heat * heat * 5.0, 0.005 + heat.powi(4) * 2.0, heat.sqrt()),
                    }
                }
                DropKind::Fire => {
                    // white-yellow at the start, through orange to red, then thin soot-coloured as it goes out
                    let age = 1.0 - d.life / d.volume;
                    let heat = (1.0 - age).powi(2);
                    let sooty = (age * 2.0 - 1.0).clamp(0.0, 1.0);
                    let glow = Vec3::new(0.25 + heat * 7.0, 0.06 + heat * heat * 3.5, 0.015 + heat.powi(3) * 0.9);
                    let colour = glow.lerp(Vec3::splat(0.05), sooty);
                    Particle {
                        position: d.position,
                        radius: d.radius * (0.5 + 1.1 * age.sqrt()),
                        velocity: d.velocity,
                        softness: 1.0,
                        color: colour.extend(0.55 * (1.0 - age * age)),
                    }
                }
                DropKind::Smoke => {
                    let age = 1.0 - d.life / d.volume;
                    Particle {
                        position: d.position,
                        radius: d.radius * (0.6 + 1.6 * age.sqrt()),
                        velocity: d.velocity,
                        softness: 1.0,
                        color: Vec4::new(0.07, 0.07, 0.075, 0.3 * (age * 6.0).min(1.0) * (1.0 - age)),
                    }
                }
                DropKind::Flash => {
                    let age = 1.0 - d.life / d.volume;
                    Particle { position: d.position, radius: d.radius, velocity: d.velocity, softness: 2.5 + age, color: d.color }
                }
                DropKind::Ring => {
                    let age = 1.0 - d.life / d.volume;
                    Particle { position: d.position, radius: d.radius * (0.15 + 0.85 * age.sqrt()), velocity: Vec3::ZERO, softness: 1.5 + age, color: d.color }
                }
                // the camera stretches a streak by how far it travels in a shutter, which is too little for a splinter's length
                DropKind::Splinter => Particle { position: d.position, radius: d.radius, velocity: d.velocity * 4.0, softness: 0.0, color: d.color },
                DropKind::Blood => Particle { position: d.position, radius: d.radius, velocity: d.velocity, softness: -0.25, color: d.color },
                DropKind::Glass | DropKind::Grit => Particle { position: d.position, radius: d.radius, velocity: d.velocity, softness: 0.0, color: d.color },
            })
            .collect();
        // a stream is one column until it breaks up: each point of it is joined to the one that left before it, and the
        // last to the wound. A rod's `velocity` is the way from one end to the other, its softness says how nearly it has
        // broken, and its color's alpha where it is along the stream, for its own ripples to go with it.
        let rod = |from: Vec3, to: Vec3, radius: f32, ripe: f32, color: Vec4, place: u32| Particle { position: (from + to) * 0.5, radius, velocity: to - from, softness: -1.0 - ripe.min(1.0), color: color.truncate().extend((place % 4096) as f32) };
        let mut newest: Vec<(&Drop, Strand)> = Vec::new();
        for d in &self.drops {
            let Some(s) = d.strand else { continue };
            let Some((before, last)) = newest.iter_mut().find(|(_, last)| last.stream == s.stream) else {
                newest.push((d, s));
                continue;
            };
            if last.place + 1 == s.place {
                particles.push(rod(before.position, d.position, 0.5 * (last.thick + s.thick), (6.0 - before.life) / last.holds, d.color, s.place));
            }
            (*before, *last) = (d, s);
        }
        for b in self.bleeders.iter().filter(|b| b.column > 0.0) {
            if let Some((d, s)) = newest.iter().find(|(_, s)| s.stream == b.id && s.place + 1 == b.sent) {
                particles.push(rod(d.position, b.mouth, b.column, 0.0, d.color, s.place + 1));
            }
        }
        particles
    }

    /// Everything to draw on surfaces, marks on things that move going with them and gone with them.
    /// Whether there's blood on anything between two corners of the world.
    pub(crate) fn lies_in(&self, low: Vec3, high: Vec3) -> bool {
        self.splats.iter().filter(|s| s.kind == DecalKind::Blood).map(|s| s.transform.w_axis.truncate()).any(|at| at.cmpge(low).all() && at.cmple(high).all())
    }

    pub fn decals(&self, world: &World) -> Vec<Decal> {
        let placed = |s: &Splat| match s.on {
            Some((body, from)) => Some(world.body(body)?.transform() * from * s.transform),
            None => Some(s.transform),
        };
        let mut decals = Vec::with_capacity(self.skids.len() + self.splats.len());
        for s in self.skids.iter().chain(&self.splats) {
            let Some(transform) = placed(s) else { continue };
            let detail = if s.kind != DecalKind::Blood {
                Vec4::ZERO
            } else if s.stay.soaks() {
                Vec4::new(s.stay.mode(), 0.0, (s.soaked / 1e-4).clamp(0.15, 0.8), 0.0)
            } else if let Form::Stain { spines, skim } = s.form {
                // what's in it, over how far it spread
                let across = s.transform.x_axis.truncate().length() * s.transform.z_axis.truncate().length();
                Vec4::new(4.0, spines, (1e3 * s.held / (std::f32::consts::FRAC_PI_4 * across)).clamp(0.05, 1.0), skim)
            } else if let Form::Streak { along, film } = s.form {
                Vec4::new(6.0, along, 1e3 * film, s.transform.x_axis.truncate().length())
            } else if let Form::Print { of, left, film } = s.form {
                Vec4::new(7.0 + of as u32 as f32, if left { 1.0 } else { -1.0 }, 1e3 * film, 0.0)
            } else if s.pool > 0.0 {
                Vec4::new(0.0, 0.0, 1e3 * pool_depth(s.stay), 0.0)
            } else {
                // a film left where a pool ran
                Vec4::new(0.0, 0.0, 0.15, 0.0)
            };
            decals.push(Decal { transform, kind: s.kind, age: s.age, seed: s.seed, opacity: if s.kind == DecalKind::Skid { s.pool } else { 1.0 }, detail });
            if s.ran > 0.0 {
                // the track of what ran down from it: wider the further it got, since more went down it
                let (top, out) = (transform.w_axis.truncate(), transform.y_axis.truncate().normalize_or(Vec3::Y));
                let down = (world.gravity - out * world.gravity.dot(out)).normalize_or_zero();
                let wide = TRACK_WIDTH * (1.0 + 1.5 * (s.ran / 0.5).min(1.0)) / 0.6;
                let long = s.ran * 0.5 + wide * 0.5;
                let transform = oriented_transform(top + down * s.ran * 0.5, out, down, long, wide, 0.12);
                decals.push(Decal { transform, kind: s.kind, age: s.age, seed: s.seed + 0.5, opacity: 1.0, detail: Vec4::new(5.0, wide / long, 0.13, 0.0) });
            }
        }
        decals
    }
}

/// Blood older than this comes off on nothing: it's clotted and tacky, s (an estimate).
const WET: f32 = 900.0;

/// The side of the cubes marks of blood are filed by, m.
const NEAR: f32 = 0.15;

/// The first and last cubes each mark has some of itself in. They come and go too often to be filed by cube: with all 4,000 marks
/// there can be, filing them again took 4 ms and a frame did it several times, where going through the lot takes a few
/// microseconds. `any` has a bit set for each cube with something in it, by `bit`, so that somewhere with no blood near it, as
/// most places are that something rests on something, is passed over at a glance.
struct Near {
    /// Each cube's three numbers packed in one, so that whether a point's is among a mark's takes two subtractions.
    cubes: Vec<(u64, u64)>,
    /// The same for each `BLOCK` of them, which came one after another and so mostly from one wound.
    blocks: Vec<(IVec3, IVec3)>,
    any: [u64; ANY],
}

const ANY: usize = 256;
const BLOCK: usize = 32;

impl Near {
    fn bit(cube: IVec3) -> (usize, u64) {
        let mixed = cube.x.wrapping_mul(73_856_093) ^ cube.y.wrapping_mul(19_349_663) ^ cube.z.wrapping_mul(83_492_791);
        (mixed as u32 as usize >> 6 & (ANY - 1), 1 << (mixed & 63))
    }

    /// 20 bits for each, which is 78 km either way, with a spare one over it.
    fn packed(cube: IVec3) -> u64 {
        const HALF: i32 = 1 << 19;
        let [x, y, z] = (cube.clamp(IVec3::splat(-HALF), IVec3::splat(HALF - 1)) + HALF).to_array().map(|n| n as u64);
        x | y << 21 | z << 42
    }

    fn add(&mut self, s: &Splat) {
        let (low, high) = cubes(s);
        if self.cubes.len().is_multiple_of(BLOCK) {
            self.blocks.push((IVec3::MAX, IVec3::MIN));
        }
        self.cubes.push((Self::packed(low), Self::packed(high)));
        if let Some(block) = self.blocks.last_mut() {
            *block = (block.0.min(low), block.1.max(high));
        }
        if (high - low).max_element() > 12 {
            // so many that it's as well to say they all have
            self.any = [u64::MAX; ANY];
            return;
        }
        for z in low.z..=high.z {
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    let (word, bit) = Self::bit(IVec3::new(x, y, z));
                    self.any[word] |= bit;
                }
            }
        }
    }

    /// Leaves out those that are `going`, once they've gone.
    fn forget(&mut self, going: &[bool]) {
        let mut going = going.iter();
        self.cubes.retain(|_| !going.next().unwrap());
        let unpacked = |n: u64| IVec3::new((n & 0xF_FFFF) as i32, (n >> 21 & 0xF_FFFF) as i32, (n >> 42 & 0xF_FFFF) as i32) - (1 << 19);
        // one with no blood to join has its first past its last, and is in none
        self.blocks = self
            .cubes
            .chunks(BLOCK)
            .map(|block| block.iter().map(|&(low, high)| (unpacked(low), unpacked(high))).filter(|(low, high)| low.cmple(*high).all()).fold((IVec3::MAX, IVec3::MIN), |all, (low, high)| (all.0.min(low), all.1.max(high))))
            .collect();
    }

    fn round(&self, point: Vec3) -> impl Iterator<Item = usize> + '_ {
        let cube = (point / NEAR).floor().as_ivec3();
        let (word, bit) = Self::bit(cube);
        let some = if self.any[word] & bit == 0 { &[][..] } else { &self.blocks[..] };
        // a spare bit set over each number stays set if what's taken off the number is no more than it
        const SPARE: u64 = 1 << 20 | 1 << 41 | 1 << 62;
        let here = Self::packed(cube);
        let holds = move |&(low, high): &(u64, u64)| ((here | SPARE) - low) & ((high | SPARE) - here) & SPARE == SPARE;
        some.iter().enumerate().rev().filter(move |(_, (low, high))| cube.cmpge(*low).all() && cube.cmple(*high).all()).flat_map(move |(k, _)| {
            let block = &self.cubes[k * BLOCK..self.cubes.len().min((k + 1) * BLOCK)];
            block.iter().enumerate().rev().filter(move |(_, cubes)| holds(cubes)).map(move |(i, _)| k * BLOCK + i)
        })
    }
}

/// The first and last cubes a mark has some of itself in, if it's blood that more can join, or none.
fn cubes(s: &Splat) -> (IVec3, IVec3) {
    if s.kind != DecalKind::Blood || s.on.is_some() || s.pool + s.held + s.soaked <= 0.0 {
        return (IVec3::MAX, IVec3::MIN);
    }
    // the marks are the middle half of their boxes, and a couple of centimetres more is near enough to run into
    let (at, up) = (s.transform.w_axis.truncate(), s.transform.y_axis.truncate().normalize_or_zero());
    let reach = s.transform.x_axis.truncate().length().max(s.transform.z_axis.truncate().length()) * 0.5 + 0.025;
    let reach = (Vec3::ONE - up.abs()) * reach + 0.02;
    (((at - reach) / NEAR).floor().as_ivec3(), ((at + reach) / NEAR).floor().as_ivec3())
}

fn surface_of(world: &World, objects: &Arena<Object>, handle: BodyHandle, normal: Vec3) -> (Stay, Option<Vec3>) {
    let Some(body) = world.body(handle) else { return (Stay::Pool, None) };
    let id = ObjectId::from_bits(body.user_data);
    let Some(obj) = objects.get(id).filter(|o| o.body == Some(handle)) else {
        return (Stay::Pool, None);
    };
    let substance = Substance::of(obj, body.density);
    let stay = match obj.substance {
        Some(Substance::Wood) => Stay::SoakGrain,
        Some(Substance::Soft | Substance::Earth) => Stay::SoakWeave,
        Some(Substance::Glass) => Stay::Bead,
        _ => match obj.material.surface {
            Surface::Wood => Stay::SoakGrain,
            Surface::Cloth | Surface::Quilted => Stay::SoakWeave,
            Surface::Glass | Surface::Paint => Stay::Bead,
            _ if substance == Substance::Wood => Stay::SoakGrain,
            _ if matches!(substance, Substance::Soft | Substance::Earth) => Stay::SoakWeave,
            _ if substance == Substance::Glass => Stay::Bead,
            Surface::Plain if obj.material.roughness < 0.25 && obj.material.metallic < 0.5 => Stay::Bead,
            _ => Stay::Pool,
        },
    };
    let grain = (stay == Stay::SoakGrain).then(|| {
        let axis = match &body.shape {
            Shape::Hull(hull) => body.rotation * longest_axis(hull),
            _ => body.rotation * Vec3::X,
        };
        let tangent = axis - normal * axis.dot(normal);
        if tangent.length_squared() > 1e-6 {
            tangent.normalize()
        } else {
            normal.any_orthonormal_vector()
        }
    });
    (stay, grain)
}

/// Whether a body is part of someone.
fn on_flesh(objects: &Arena<Object>, handle: BodyHandle, body: &Body) -> bool {
    objects.get(ObjectId::from_bits(body.user_data)).is_some_and(|o| o.body == Some(handle) && o.bleeds)
}

/// Samples the floor directly under `pos` and at four cardinal points around it to find height
/// gradients, dips, gutters and walls. Returns `(snapped_pos, surface_normal, downhill_tangent, hit_body)`.
fn sample_ground(world: &World, objects: &Arena<Object>, pos: Vec3, up: Vec3, radius: f32) -> Option<(Vec3, Vec3, Vec3, BodyHandle)> {
    // not up onto someone lying in it: the pool wouldn't go with them when they move
    let solid = |handle: BodyHandle, b: &Body| !b.is_dynamic() || (b.is_sleeping() && !on_flesh(objects, handle, b));
    let center = world.raycast_filtered(pos + up * 0.08, Vec3::NEG_Y, 0.24, solid)?;
    if center.normal.y <= 0.7 {
        return None;
    }
    let h0 = center.point.y;
    let normal = center.normal;
    let snapped = center.point + normal * 0.01;
    let probe = (radius * 0.85).clamp(0.04, 0.22);

    let dirs = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];
    let mut heights = [h0; 4];
    let mut blocked = [false; 4];
    for (k, dir) in dirs.iter().enumerate() {
        if let Some(hit) = world.raycast_filtered(pos + *dir * probe + Vec3::Y * 0.12, Vec3::NEG_Y, 0.28, solid) {
            if hit.normal.y > 0.7 && hit.point.y - h0 <= 0.012 {
                heights[k] = hit.point.y;
            } else {
                blocked[k] = true;
            }
        } else {
            blocked[k] = true;
        }
    }

    let grad_axis = |pos_i: usize, neg_i: usize| -> f32 {
        let g = match (blocked[pos_i], blocked[neg_i]) {
            (false, false) => (heights[neg_i] - heights[pos_i]) / (2.0 * probe),
            (false, true) if heights[pos_i] < h0 - 0.002 => (h0 - heights[pos_i]) / probe,
            (true, false) if heights[neg_i] < h0 - 0.002 => -(h0 - heights[neg_i]) / probe,
            _ => 0.0,
        };
        if (blocked[pos_i] && g > 0.0) || (blocked[neg_i] && g < 0.0) { 0.0 } else { g }
    };
    let neighbor_grad = Vec3::new(grad_axis(0, 1), 0.0, grad_axis(2, 3));

    let g_dir = world.gravity.normalize_or(Vec3::NEG_Y);
    let mut tangent_slope = g_dir - normal * g_dir.dot(normal);
    if (blocked[0] && tangent_slope.x > 0.0) || (blocked[1] && tangent_slope.x < 0.0) {
        tangent_slope.x = 0.0;
    }
    if (blocked[2] && tangent_slope.z > 0.0) || (blocked[3] && tangent_slope.z < 0.0) {
        tangent_slope.z = 0.0;
    }

    let raw = if neighbor_grad.length_squared() > tangent_slope.with_y(0.0).length_squared() {
        neighbor_grad - normal * neighbor_grad.dot(normal)
    } else {
        tangent_slope
    };
    Some((snapped, normal, raw, center.body))
}

/// How big a drop with `volume` m³ in it is, m from its middle.
fn drop_radius(volume: f32) -> f32 {
    (volume * 0.2387).cbrt()
}

/// How long a column of blood `radius` m thick holds together in the air. Surface tension pinches it into drops
/// (Rayleigh): the ripple that grows fastest on it grows at 0.34·√(σ/ρa³), and the column is through once that has
/// grown some e¹⁰ times, an estimate between the e¹² of a smooth nozzle and a ragged cut end. A column 2.4 mm
/// across holds for 0.17 s, half a meter at 3 m/s; one 1 mm across for 0.04 s.
fn breakup_time(radius: f32) -> f32 {
    10.0 / 0.34 * (DENSITY * radius.powi(3) / TENSION).sqrt()
}

/// How many times its own width a drop of blood spreads to, striking square on at `speed` m/s:
/// D/D₀ = Re^⅕·√P/(1.24 + √P) with P = We·Re^(-2/5) (Laan et al. 2014, Phys. Rev. Applied 2:044018, fitted to
/// blood among other liquids). A 4.5 mm drop that fell a meter spreads 4.6 times, a 1 mm one at 5 m/s 3.3.
fn spread(radius: f32, speed: f32) -> f32 {
    let reynolds = DENSITY * speed * 2.0 * radius / VISCOSITY;
    let weber = DENSITY * speed * speed * 2.0 * radius / TENSION;
    let p = (weber * reynolds.powf(-0.4)).sqrt();
    (reynolds.powf(0.2) * p / (1.24 + p)).max(1.0)
}

/// Seconds until a pool of `volume` m³ clots enough to stop flowing (estimate: 2 to 5 minutes).
fn clot_time(volume: f32) -> f32 {
    120.0 + 180.0 * (volume / 1e-4).min(1.0)
}

/// A pool's radius goes with the square root of what's in it, since it spreads till it's only so deep.
fn pool_radius(volume: f32, stay: Stay) -> f32 {
    (volume / (std::f32::consts::PI * pool_depth(stay))).sqrt().min(1.5)
}

/// How deep blood stands on a floor, m.
fn pool_depth(stay: Stay) -> f32 {
    if stay == Stay::Bead { BEAD_DEPTH } else { POOL_DEPTH }
}

fn soak_radius(volume: f32) -> f32 {
    (volume / (std::f32::consts::PI * SOAK_DEPTH)).sqrt().min(0.65)
}

fn oriented_transform(point: Vec3, normal: Vec3, along: Vec3, x_half: f32, z_half: f32, depth: f32) -> Mat4 {
    let n = normal.normalize_or(Vec3::Y);
    let tangent = along - n * along.dot(n);
    let x = if tangent.length_squared() > 1e-6 { tangent.normalize() } else { n.any_orthonormal_vector() };
    let z = x.cross(n);
    Mat4::from_cols((x * x_half).extend(0.0), (n * depth).extend(0.0), (z * z_half).extend(0.0), point.extend(1.0))
}

/// Box whose local Y runs along `normal`, stretched along `smear`.
fn decal_transform(point: Vec3, normal: Vec3, size: f32, smear: Vec3, depth: f32) -> Mat4 {
    let n = normal.normalize();
    let along = smear - n * smear.dot(n);
    let (x, stretch) = if along.length_squared() > 1e-6 {
        (along.normalize(), 1.0 + along.length().min(2.0))
    } else {
        (n.any_orthonormal_vector(), 1.0)
    };
    let z = x.cross(n);
    Mat4::from_cols((x * size * stretch).extend(0.0), (n * depth).extend(0.0), (z * size).extend(0.0), point.extend(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;
    use glengine_physics::Shape;
    use glengine_render::Material;

    #[test]
    fn skid_segments_drop_oldest_first_at_the_cap() {
        let mut gore = Gore { max_skids: 2, ..Gore::default() };
        for x in 0..3 {
            gore.skid(Vec3::new(x as f32, 0.0, 0.0), Vec3::Y, Vec3::Z, Vec2::new(0.15, 0.2), 0.5, false);
        }
        assert_eq!(gore.skids.len(), 2);
    }

    #[test]
    fn spatter_at_the_cap_goes_before_a_pool_or_a_bullet_mark() {
        let mut gore = Gore { max_splats: 3, ..Gore::default() };
        gore.splat(Vec3::ZERO, Vec3::Y, 0.4, Vec3::ZERO);
        gore.scorch(Vec3::X, Vec3::Y, 0.01);
        for x in 2..6 {
            gore.splat(Vec3::X * x as f32, Vec3::Y, 0.01, Vec3::ZERO);
        }
        assert_eq!(gore.splats.len(), 3);
        assert!(gore.splats.iter().any(|s| s.kind == DecalKind::Blood && s.transform.x_axis.length() > 0.3));
        assert!(gore.splats.iter().any(|s| s.kind == DecalKind::Scorch));
        assert_eq!(gore.splats.back().unwrap().transform.w_axis.x, 5.0);
    }

    /// A cut carotid on something fixed at neck height, spurting along X, and the world it's in.
    fn spurting() -> (Gore, World) {
        let mut world = World::new();
        let neck = world.add_body(Body::new_static(Shape::sphere(0.01)).with_position(Vec3::new(0.0, 1.5, 0.0)));
        let mut gore = Gore::default();
        gore.attach_body_bleeder(neck, Vec3::ZERO, Vec3::X, Bleed::vessel(0.0037, true, true));
        (gore, world)
    }

    #[test]
    fn a_spurt_leaves_as_one_column_that_breaks_into_drops() {
        let (mut gore, world) = spurting();
        let objects: Arena<Object> = Arena::new();
        for _ in 0..30 {
            gore.update(&world, &objects, 1.0 / 60.0);
        }
        let particles = gore.particles();
        let rods: Vec<&Particle> = particles.iter().filter(|p| p.softness < -0.5).collect();
        let ends = |p: &Particle| (p.position - p.velocity * 0.5, p.position + p.velocity * 0.5);
        let mouth = Vec3::new(0.0, 1.5, 0.0);
        assert!(rods.len() > 5, "{} lengths of column", rods.len());
        // end to end with no gap, the last at the wound
        for rod in &rods {
            let near = ends(rod).1;
            assert!(near.distance(mouth) < 1e-4 || rods.iter().any(|next| ends(next).0.distance(near) < 1e-4), "a gap in the column at {near}");
        }
        assert!(rods.iter().any(|rod| ends(rod).1.distance(mouth) < 1e-4), "the column doesn't reach back to the wound");
        // it holds together for some tens of centimeters, and is drops beyond that
        let reach = rods.iter().map(|rod| ends(rod).0.x).fold(0.0, f32::max);
        assert!((0.2..0.9).contains(&reach), "the column is {reach} m long");
        assert!(gore.drops.iter().any(|d| d.position.x > reach + 0.05), "nothing has broken away past the column");
    }

    #[test]
    fn a_thicker_column_holds_together_for_longer() {
        let (thin, thick) = (breakup_time(0.0005), breakup_time(0.0012));
        assert!((0.03..0.06).contains(&thin) && (0.13..0.2).contains(&thick), "{thin} s and {thick} s");
    }

    #[test]
    fn a_stream_against_a_wall_leaves_a_few_stains_that_run_down() {
        let (mut gore, mut world) = spurting();
        world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.1, 2.0, 2.0))).with_position(Vec3::new(0.6, 2.0, 0.0)));
        let objects: Arena<Object> = Arena::new();
        for _ in 0..90 {
            gore.update(&world, &objects, 1.0 / 60.0);
        }
        // some ninety drops a second struck it: they gathered where they landed instead of each leaving a dot
        let stains = gore.splats.iter().filter(|s| matches!(s.form, Form::Stain { .. })).count();
        assert!((1..40).contains(&stains), "{stains} stains");
        let longest = gore.splats.iter().map(|s| s.ran).fold(0.0, f32::max);
        assert!(longest > 0.05, "nothing ran down the wall ({longest} m)");
        assert!(gore.decals(&world).iter().any(|d| d.detail.x == 5.0), "the run isn't drawn");
    }

    #[test]
    fn each_beat_sweeps_the_stream_up_and_down_a_wall() {
        let (mut gore, mut world) = spurting();
        world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.1, 2.0, 2.0))).with_position(Vec3::new(0.6, 2.0, 0.0)));
        gore.bleeders[0].person = Some(0);
        let objects: Arena<Object> = Arena::new();
        for step in 0..120 {
            // a heart at seventy a minute
            gore.pulses = vec![Pulse { phase: (step as f32 / 60.0 * 70.0 / 60.0).fract(), heart: 1.3, ..Pulse::RESTING }];
            gore.update(&world, &objects, 1.0 / 60.0);
        }
        let stains: Vec<Vec3> = gore.splats.iter().filter(|s| s.held > 0.0).map(|s| s.transform.w_axis.truncate()).collect();
        let span = |of: fn(&Vec3) -> f32| stains.iter().map(of).fold(f32::MIN, f32::max) - stains.iter().map(of).fold(f32::MAX, f32::min);
        assert!(stains.len() >= 6, "the sweep left only {} stains", stains.len());
        assert!(span(|at| at.y) > 0.06, "where it lands moved {} m up and down", span(|at| at.y));
        assert!(span(|at| at.z) > 0.03, "where it lands moved {} m across", span(|at| at.z));
    }

    #[test]
    fn a_drop_striking_at_a_slant_leaves_a_stain_as_long_as_the_sine_says() {
        let mut world = World::new();
        let floor = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.0, 0.1, 2.0))).with_position(Vec3::new(0.0, -0.1, 0.0)));
        let objects: Arena<Object> = Arena::new();
        let mut gore = Gore::default();
        // at thirty degrees to the floor
        gore.land(&world, &objects, floor, Vec3::ZERO, Vec3::Y, 0.002, Vec3::new(3.0_f32.sqrt(), -1.0, 0.0) * 2.0, 3e-8);
        let stain = gore.splats.back().unwrap();
        let (long, wide) = (stain.transform.x_axis.truncate(), stain.transform.z_axis.truncate().length());
        assert!((wide / long.length() - 0.5).abs() < 1e-3, "width over length is {}", wide / long.length());
        assert!(long.normalize().dot(Vec3::X) > 0.999, "its tail doesn't point the way the drop was going");
        // a 4 mm drop square on at 4.4 m/s, as from a meter up, spreads to 15 to 20 mm
        let fallen = 0.004 * spread(0.002, 4.4);
        assert!((0.015..0.02).contains(&fallen), "{fallen} m");
    }

    #[test]
    fn parked_tires_make_no_smoke_dust_or_sparks() {
        let mut gore = Gore::default();
        gore.tire_smoke(Vec3::ZERO, Vec3::ZERO, 0.0, 1.0 / 60.0);
        gore.tire_dust(Vec3::ZERO, Vec3::ZERO, 0.0, 1.0 / 60.0);
        gore.sparks(Vec3::ZERO, Vec3::Y, 0);
        assert!(gore.drops.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn blood_poured_on_a_ten_degree_slope_runs_downhill() {
        crate::context::tests::with_test_context(|ctx| {
            let slope = Quat::from_rotation_x(10.0_f32.to_radians());
            ctx.spawn(Body::new_static(Shape::Plane).with_rotation(slope), Material::CONCRETE);
            let dt = 1.0 / 60.0;
            for step in 0..300 {
                if step % 2 == 0 && step < 120 {
                    ctx.gore.drip(Vec3::new(0.0, 0.15, 0.0), Vec3::new(0.0, -0.5, 0.0));
                }
                ctx.gore.update(&ctx.world, &ctx.objects, dt);
            }
            assert!(!ctx.gore.splats.is_empty(), "expected blood on the slope");
            let downhill: f32 = ctx
                .gore
                .splats
                .iter()
                .map(|s| {
                    let center = s.transform.w_axis.truncate();
                    let radius = s.transform.x_axis.truncate().length().max(s.transform.z_axis.truncate().length());
                    // how much of the pool/rivulet's span lies downhill of where the drops hit (z = 0)
                    (center.z + radius * 0.5).max(0.0) - (-center.z + radius * 0.5).max(0.0)
                })
                .sum();
            let avg_z: f32 = ctx.gore.splats.iter().map(|s| s.transform.w_axis.z).sum::<f32>() / ctx.gore.splats.len() as f32;
            assert!(avg_z > 0.15 && downhill > 0.15, "blood stayed where it landed (avg_z={avg_z:.3}, downhill={downhill:.3})");
        });
    }

    #[cfg(windows)]
    #[test]
    fn blood_on_a_wooden_floor_soaks_in_with_no_standing_pool() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), Material::WOOD);
            let dt = 1.0 / 60.0;
            for step in 0..120 {
                if step % 2 == 0 && step < 60 {
                    ctx.gore.drip(Vec3::new(0.0, 0.15, 0.0), Vec3::new(0.0, -0.5, 0.0));
                }
                ctx.gore.update(&ctx.world, &ctx.objects, dt);
            }
            assert!(!ctx.gore.splats.is_empty(), "expected soaked stain on wooden floor");
            assert!(ctx.gore.splats.iter().all(|s| s.pool == 0.0), "blood formed a standing pool on bare wood");
            assert!(ctx.gore.splats.iter().any(|s| s.soaked > 0.0 && s.stay == Stay::SoakGrain));
        });
    }

    #[cfg(windows)]
    #[test]
    fn blood_gathers_in_a_gutter_and_stops_at_a_wall() {
        crate::context::tests::with_test_context(|ctx| {
            let slope = Quat::from_rotation_x(10.0_f32.to_radians());
            // sloped ramp ending at z = 0.6 where it meets a flat gutter floor and a wall at z = 0.9
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.05, 0.8))).with_position(Vec3::new(0.0, 0.05, 0.0)).with_rotation(slope), Material::CONCRETE);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.05, 0.4))).with_position(Vec3::new(0.0, -0.14, 0.85)), Material::CONCRETE);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.4, 0.1))).with_position(Vec3::new(0.0, 0.2, 1.0)), Material::BRICK);

            let dt = 1.0 / 60.0;
            for step in 0..420 {
                if step % 2 == 0 && step < 100 {
                    ctx.gore.drip(Vec3::new(0.0, 0.15, 0.0), Vec3::new(0.0, -0.5, 0.0));
                }
                ctx.gore.update(&ctx.world, &ctx.objects, dt);
            }
            let pools: Vec<_> = ctx.gore.splats.iter().filter(|s| s.pool > 0.0).collect();
            assert!(!pools.is_empty(), "expected pooled blood in the gutter");
            for p in &pools {
                let z = p.transform.w_axis.z;
                assert!(z > 0.35 && z < 0.92, "pool failed to gather before the wall (z={z:.3})");
            }
        });
    }

    #[cfg(windows)]
    #[test]
    fn blood_beads_on_gloss_paint_and_glass_and_soaks_cloth_and_soil() {
        crate::context::tests::with_test_context(|ctx| {
            let drop_at = |ctx: &mut crate::Context, x: f32| {
                for _ in 0..20 {
                    ctx.gore.drip(Vec3::new(x, 0.15, 0.0), Vec3::new(0.0, -0.5, 0.0));
                }
            };
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.8, 0.05, 0.8))).with_position(Vec3::new(0.0, -0.05, 0.0)), Material::CONCRETE);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.8, 0.05, 0.8))).with_position(Vec3::new(3.0, -0.05, 0.0)), crate::CAR_PAINT);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.8, 0.05, 0.8))).with_position(Vec3::new(6.0, -0.05, 0.0)), Material::GLASS);
            ctx.spawn(
                Body::new_static(Shape::cuboid(Vec3::new(0.8, 0.05, 0.8))).with_position(Vec3::new(9.0, -0.05, 0.0)),
                Material::new(Vec3::new(0.2, 0.2, 0.25), 0.98, 0.0, Surface::Cloth),
            );
            let soil = ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.8, 0.05, 0.8))).with_position(Vec3::new(12.0, -0.05, 0.0)), Material::CONCRETE);
            ctx.objects.get_mut(soil).unwrap().substance = Some(Substance::Earth);

            for x in [0.0, 3.0, 6.0, 9.0, 12.0] {
                drop_at(ctx, x);
            }
            for _ in 0..30 {
                ctx.gore.update(&ctx.world, &ctx.objects, 1.0 / 60.0);
            }

            let near = |x: f32| -> Splat {
                *ctx.gore.splats.iter().find(|s| (s.transform.w_axis.x - x).abs() < 0.5).expect("missing splat")
            };
            let concrete = near(0.0);
            let paint = near(3.0);
            let glass = near(6.0);
            let cloth = near(9.0);
            let earth = near(12.0);

            assert_eq!(concrete.stay, Stay::Pool);
            assert_eq!(paint.stay, Stay::Bead);
            assert_eq!(glass.stay, Stay::Bead);
            assert!(paint.transform.x_axis.truncate().length() < concrete.transform.x_axis.truncate().length());
            assert!(glass.transform.x_axis.truncate().length() < concrete.transform.x_axis.truncate().length());
            assert_eq!(cloth.stay, Stay::SoakWeave);
            assert_eq!(earth.stay, Stay::SoakWeave);
            assert_eq!(cloth.pool, 0.0);
            assert_eq!(earth.pool, 0.0);
            assert!(cloth.soaked > 0.0 && earth.soaked > 0.0);
        });
    }

    #[cfg(windows)]
    #[test]
    fn blood_stops_flowing_as_it_clots() {
        crate::context::tests::with_test_context(|ctx| {
            let slope = Quat::from_rotation_x(10.0_f32.to_radians());
            ctx.spawn(Body::new_static(Shape::Plane).with_rotation(slope), Material::CONCRETE);
            let dt = 1.0 / 60.0;
            for _ in 0..10 {
                ctx.gore.drip(Vec3::new(0.0, 0.15, 0.0), Vec3::new(0.0, -0.5, 0.0));
            }
            for _ in 0..30 {
                ctx.gore.update(&ctx.world, &ctx.objects, dt);
            }
            let pool = ctx.gore.splats.iter_mut().find(|s| s.pool > 0.0).unwrap();
            pool.age = clot_time(pool.pool) + 1.0;
            let before = pool.transform.w_axis.truncate();
            for _ in 0..60 {
                ctx.gore.update(&ctx.world, &ctx.objects, dt);
            }
            let after = ctx.gore.splats.iter().find(|s| s.pool > 0.0).unwrap().transform.w_axis.truncate();
            assert!(before.distance(after) < 1e-4, "clotted pool kept flowing ({before:?} -> {after:?})");
        });
    }

    #[cfg(windows)]
    #[test]
    fn measure_many_pools() {
        crate::context::tests::with_test_context(|ctx| {
            let slope = Quat::from_rotation_x(10.0_f32.to_radians());
            ctx.spawn(Body::new_static(Shape::Plane).with_rotation(slope), Material::CONCRETE);
            // add some obstacles to represent a street-like BVH
            for i in 0..200 {
                let x = (i % 20) as f32 * 2.0 - 20.0;
                let z = (i / 20) as f32 * 2.0 - 10.0;
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::splat(0.3))).with_position(Vec3::new(x, -5.0, z)), Material::CONCRETE);
            }
            // create 200 distinct pools spread apart so they don't merge
            for i in 0..200 {
                let x = (i % 20) as f32 * 1.5 - 15.0;
                let z = (i / 20) as f32 * 1.5 - 7.0;
                let y = -z * 10.0_f32.to_radians().tan();
                // one drop alone is a stain: it takes more to make a pool that flows
                for _ in 0..3 {
                    ctx.gore.drip(Vec3::new(x, y + 0.05, z), Vec3::new(0.0, -0.5, 0.0));
                }
            }
            let dt = 1.0 / 60.0;
            for _ in 0..10 {
                ctx.gore.update(&ctx.world, &ctx.objects, dt);
            }
            let pools = ctx.gore.splats.iter().filter(|s| s.pool > 0.0).count();
            let start = std::time::Instant::now();
            for _ in 0..120 {
                ctx.gore.update(&ctx.world, &ctx.objects, dt);
            }
            let ms = start.elapsed().as_secs_f64() * 1000.0 / 120.0;
            assert!(pools >= 150);
            assert!(ms < 2.0, "too slow: {ms:.3} ms/frame");
        });
    }
}
