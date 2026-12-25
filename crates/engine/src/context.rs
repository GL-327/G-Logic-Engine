use crate::ballistics::{Bullet, ShotRecord, Substance};
use crate::FIXED_DT;
use crate::build::Build;
use crate::car::{self, Car};
use crate::carve;
use crate::electrics::{self, Electrics};
use crate::face::Features;
use crate::flesh::{self, Flesh};
use crate::folk::{Alarm, AlarmKind};
use crate::gore::Gore;
use crate::gut;
use crate::holes::Hole;
use crate::human::{self, Human};
use crate::injury::Harm;
use crate::input::Input;
use crate::meshing::{box_face, broken_mesh, crack_mesh, crazed_mesh, hull_mesh, hull_mesh_with, lump, masonry_mesh, rounded_hull, DentMesh};
use crate::figure::{self, Figures};
use crate::fixtures::{HungDoor, Switch};
use crate::items::{self, Blooded, Item, PassThrough};
use crate::opening;
use crate::parting::{print_on, seen_at};
use crate::puppet::{self, Puppet, PuppetId};
use crate::gobbets::Gobbets;
use crate::racks::{self, Racks};
use crate::rubble::{GrainShape, Rubble};
use crate::sound::{SoundEngine, SoundKind};
use crate::tear;
use crate::drape::Hangs;
use crate::workshop::{by_next_frame, later, soon, Later};
use glam::{Mat4, Quat, Vec3, Vec4};
use glengine_physics::{Arena, Body, BodyHandle, Cracking, Fragment, Handle, HashMap, Hull, Rng, Shape, World};
use glengine_render::{Camera, DrawItem, Frame, MadeMesh, Material, MeshData, MeshId, Particle, PointLight, Renderer, Room, Sun, Surface, Ui};
use std::collections::{hash_map::DefaultHasher, VecDeque};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};
use rayon::prelude::*;
use winit::window::{CursorGrabMode, Window};

/// What came of moving everyone's blood on by a frame: how long it took, s, and whether any of it stained somebody and what the
/// clock of the blood on them says, if it soaked in as well.
struct Bled {
    bleeding: f32,
    soaking: f32,
    soaked: Option<(bool, f32)>,
    /// Whose skin has been coloured again, and which stretch of its vertices.
    restained: Option<(usize, Range<usize>)>,
}

/// Moves blood on by `dt`, and what's on people by `soaks` if it's time for that, and colours the skin of `restains` again.
#[allow(clippy::too_many_arguments)]
fn bleed(humans: &mut [Human], gore: &mut Gore, objects: &Arena<Object>, world: &World, time: f32, dt: f32, soaks: Option<f32>, restains: Option<usize>) -> Bled {
    let start = Instant::now();
    gore.update(world, objects, dt);
    let bleeding = start.elapsed().as_secs_f32();
    let soaked = soaks.map(|dt| flesh::soak(humans, gore, objects, world, time, dt));
    let restained = restains.and_then(|i| Some((i, humans.get_mut(i)?.flesh.restain()?)));
    Bled { bleeding, soaking: start.elapsed().as_secs_f32() - bleeding, soaked, restained }
}

pub type ObjectId = Handle;

/// How a material fails once an impact beats its toughness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    /// Brittle solids (concrete, brick, bone, wood): breaks into irregular chunks around the hit.
    Crumble { pieces: usize },
    /// Annealed glass: radial and ring cracks spreading from the hit point.
    Shatter,
    /// Tempered glass: the whole pane bursts into `cell`-sized cubes.
    Dice { cell: f32 },
    /// Two sheets of annealed glass bonded to a plastic layer: it cracks where it's hit but holds
    /// together in its frame, and only tears under a blow `tears` times its toughness.
    Laminate { tears: f32 },
    /// Ductile metal: dents instead of breaking. `stiffness` is impact (N·s) per meter of dent.
    Dent { stiffness: f32, max_depth: f32 },
}

/// Which way a material would rather crack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grain {
    /// Breaks about evenly every way: concrete, granite, bone.
    None,
    /// Splits along its length and splinters, like timber: wood is 20-40x weaker across the
    /// grain than along it.
    Long,
    /// Snaps across its length into a few chunks, like a fired brick.
    Across,
    /// Splits into slabs along horizontal bedding planes, like limestone, sandstone and slate.
    Bedded,
}

impl Grain {
    /// Per-axis weights for splitting a hull this way (see `glengine_physics::fracture::voronoi`).
    fn weights(self, hull: &Hull) -> Vec3 {
        let longest = longest_axis(hull);
        match self {
            Grain::None => Vec3::ONE,
            Grain::Long => Vec3::ONE - longest * (1.0 - 1.0 / 25.0),
            Grain::Across => longest + (Vec3::ONE - longest) * 0.05,
            Grain::Bedded => Vec3::new(1.0, 4.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Destructible {
    pub inner: Material,
    /// Impact (N·s) a hit has to beat before anything happens.
    pub toughness: f32,
    pub failure: Failure,
    /// Pieces smaller than this (m³) stop breaking further.
    pub min_volume: f32,
    /// Tensile strength of the material itself (Pa). Hits too weak to crumble it chip and crack
    /// it instead, and the cracked pieces hold together this strongly. Zero for materials that
    /// don't crack that way.
    pub strength: f32,
    pub grain: Grain,
}

impl Destructible {
    pub fn concrete() -> Self {
        Self { inner: Material::CONCRETE.broken(), toughness: 400.0, failure: Failure::Crumble { pieces: 18 }, min_volume: 0.001, strength: 3.0e6, grain: Grain::None }
    }

    /// Set so one thrown at a wall or dropped from upstairs onto concrete usually breaks (a guess).
    pub fn brick() -> Self {
        Self { inner: Material::BRICK.broken(), toughness: 26.0, failure: Failure::Crumble { pieces: 11 }, min_volume: 0.0001, strength: 2.5e6, grain: Grain::Across }
    }

    pub fn wood() -> Self {
        Self { inner: Material::WOOD, toughness: 45.0, failure: Failure::Crumble { pieces: 12 }, min_volume: 0.0003, strength: 4.0e6, grain: Grain::Long }
    }

    pub fn flesh() -> Self {
        Self { inner: Material::FLESH, toughness: 70.0, failure: Failure::Crumble { pieces: 6 }, min_volume: 0.0006, strength: 0.0, grain: Grain::None }
    }

    /// Annealed window glass. Very little gets through it.
    pub fn glass() -> Self {
        Self { inner: Material::GLASS_EDGE, toughness: 1.5, failure: Failure::Shatter, min_volume: 2.5e-7, strength: 0.0, grain: Grain::None }
    }

    /// Toughened safety glass, about four times as strong as annealed. It comes down in clumps of
    /// dice still hanging together, which fall apart on landing.
    pub fn tempered_glass() -> Self {
        Self { inner: Material::GLASS_EDGE, toughness: 6.0, failure: Failure::Dice { cell: 0.011 }, min_volume: 0.00001, strength: 0.0, grain: Grain::None }
    }

    /// What it weighs, kg/m³, for what's broken out of something fixed, whose weight nothing had asked.
    pub(crate) fn weighs(&self) -> f32 {
        match (self.failure, self.grain) {
            (Failure::Dent { .. }, _) => 7800.0,
            (_, Grain::Long) => 550.0,
            _ => 2000.0,
        }
    }

    /// The blow (N·s) that tears laminated glass open.
    fn tears_at(&self) -> f32 {
        match self.failure {
            Failure::Laminate { tears } => self.toughness * tears,
            _ => f32::INFINITY,
        }
    }

    /// A car windscreen: 6 mm of laminated glass. The tear threshold is a rough estimate: an
    /// approval-test ball should only craze it, while a 190 kg ball at 10 m/s tears through.
    pub fn laminated_glass() -> Self {
        Self { inner: Material::GLASS_EDGE, toughness: 2.0, failure: Failure::Laminate { tears: 50.0 }, min_volume: 0.0004, strength: 0.0, grain: Grain::None }
    }

    /// The smallest hit (N·s) that chips or cracks it: a fifth of its toughness, or a tenth from an
    /// edge or corner, which concentrates the blow. `None` for materials that don't crack that way.
    pub fn chips_at(&self, sharp: bool) -> Option<f32> {
        (self.strength > 0.0).then_some(self.toughness * if sharp { 0.1 } else { 0.2 })
    }

    /// What its small bits look like, if it leaves any: flesh and sheet metal don't.
    pub(crate) fn grains(&self) -> Option<GrainShape> {
        match self.failure {
            Failure::Crumble { .. } if self.strength <= 0.0 => None,
            Failure::Crumble { .. } if self.grain == Grain::Long => Some(GrainShape::Splinter),
            Failure::Crumble { .. } => Some(GrainShape::Chunk),
            Failure::Shatter | Failure::Laminate { .. } => Some(GrainShape::Shard),
            Failure::Dice { .. } => Some(GrainShape::Dice),
            Failure::Dent { .. } => None,
        }
    }

    pub fn is_glass(&self) -> bool {
        matches!(self.failure, Failure::Shatter | Failure::Dice { .. } | Failure::Laminate { .. })
    }

    /// Car-body sheet steel over a frame: yields early, dents a lot, never shatters.
    pub fn sheet_steel() -> Self {
        Self {
            inner: Material::STEEL,
            toughness: 400.0,
            failure: Failure::Dent { stiffness: 30000.0, max_depth: 0.35 },
            min_volume: 0.0,
            strength: 0.0,
            grain: Grain::None,
        }
    }
}

pub struct Object {
    pub mesh: MeshId,
    pub body: Option<BodyHandle>,
    /// Used when there's no body.
    pub transform: Mat4,
    pub material: Material,
    pub detail_origin: Vec3,
    pub(crate) tire_surface: Option<(f32, f32)>,
    /// Cut flesh shows a body's insides (see `DrawItem::anatomy`).
    pub anatomy: Option<(f32, u32)>,
    pub destructible: Option<Destructible>,
    pub bleeds: bool,
    /// A person's skin: see `DrawItem::skin`.
    pub(crate) skin: Vec4,
    /// Not drawn for now.
    pub(crate) hidden: bool,
    pub(crate) dent: Option<Box<DentMesh>>,
    /// Extra yield strength from work hardening: crushed metal gets stiffer.
    pub(crate) hardened: f32,
    /// Glass shards: where (world space) and when (`Context::time`) the cracks that made them started.
    pub(crate) crack: Option<(Vec3, f32)>,
    /// What it's made of, where `Substance::of` would guess wrong.
    pub substance: Option<Substance>,
    /// How much of it bullets have knocked out, m³.
    pub(crate) worn: f32,
    /// A laminated pane's mesh with the cracks it's collected so far.
    pub(crate) cracked: Option<Box<MeshData>>,
    /// Masonry: its mortar, and which of its faces (see `meshing::box_face`) were bedded in it.
    /// Pieces that break away keep the mortar on those faces.
    pub(crate) mortar: Option<(Material, [bool; 6])>,
    /// Part of what's solid of a bay of shelving (see `racks`).
    pub(crate) rack: Option<u32>,
    /// A block of a building (see `built`).
    pub(crate) built: Option<Box<crate::built::Built>>,
    /// What's drawn of what it broke from, and where in that it is, where its pieces have to be faced with the same.
    pub(crate) seen: Option<(Arc<MeshData>, Vec3)>,
    /// Bits of something that's been broken, which can go on as rubble if there's too much of it about (see `thin_out`).
    pub(crate) debris: bool,
    /// Which goods it is, if it's come off a shelf and is still in its pack.
    pub goods: Option<u32>,
    /// What the game calls it, if it's said (see `Context::call`).
    pub(crate) name: Option<&'static str>,
}

impl Object {
    pub(crate) fn new(mesh: MeshId, body: Option<BodyHandle>, material: Material) -> Object {
        Object {
            mesh,
            body,
            transform: Mat4::IDENTITY,
            material,
            detail_origin: Vec3::ZERO,
            tire_surface: None,
            anatomy: None,
            destructible: None,
            bleeds: false,
            skin: Vec4::ZERO,
            hidden: false,
            dent: None,
            hardened: 0.0,
            crack: None,
            cracked: None,
            substance: None,
            worn: 0.0,
            mortar: None,
            rack: None,
            built: None,
            seen: None,
            debris: false,
            goods: None,
            name: None,
        }
    }
}

/// How fast cracks run through soda-lime glass, m/s. They cross a whole window in under a
/// millisecond, which is only visible in deep slow motion.
const CRACK_SPEED: f32 = 1500.0;

struct Flash {
    light: PointLight,
    life: f32,
    duration: f32,
}

/// Broken pieces lighter than this (kg), a 6 cm lump of stone or a splinter as long as a hand, are
/// rubble rather than bodies. Glass goes by size (m³), a 6 cm shard of window glass.
const RUBBLE_MASS: f32 = 0.4;
/// Slivers lighter than this (kg) go to rubble even if something still holds them: between two heavy
/// things the solver can only fling them.
const SLIVER_MASS: f32 = 0.03;
const SHARD_VOLUME: f32 = 2.0e-7;
/// Toughened glass hangs together in clumps about this far across, m, until something jars them.
const CLUMP: f32 = 0.16;
/// Energy that tears a windscreen open, J: a guess at twice what gets a 2.26 kg ball through one, since
/// the holes that matter here are bigger.
const TEARS_LAMINATE: f32 = 250.0;
/// Laminated glass that does tear comes away in floppy pieces about this far across, m.
const FLAP: f32 = 0.45;
/// A shard of window glass this big across, m², a hand's width each way, breaks landing on an edge at
/// `SHARD_SPEED`. Bigger ones break slower and smaller ones faster (see `shard_toughness`).
const SHARD_AREA: f32 = 0.01;
/// How much of a sheet's width a tear has to cross before it parts: what's left of it then carries more than mild
/// steel's 410 MPa breaking stress at the 250 MPa it yields at, which the metal round a dent torn that far is at.
/// 1 - 250/410.
const TEARS_THROUGH: f32 = 0.4;
/// m/s: what bends a shard of float glass (70 GPa, 2500 kg/m³) to the 87 MPa a piece that size breaks at (see
/// `shard_toughness`).
const SHARD_SPEED: f32 = 2.2;

/// The blow (N·s) that breaks a shard of glass `mass` kg in the shape of `hull`, landing on something hard or hit
/// by something. Landing on an edge it bends, and the energy it lands with bends it to its breaking stress σ once
/// ½·m·v² = k·σ²·V/(2E), with about a ninth of it bent as hard as the worst of it (k, a beam loaded in the middle).
/// Its mass and volume go out: v = σ·√(k/(ρ·E)), the same for every size of shard but for σ. Glass breaks at its
/// worst flaw, and a bigger piece has worse ones: by Weibull's statistics, with the modulus of 7 float glass has
/// (see `Context::hit_glass`), its strength goes as its area to the -1/7. So a 30 cm shard breaks landing at
/// 1.6 m/s, one a hand across at 2.2 and a 2 cm one at 3.5.
pub(crate) fn shard_toughness(mass: f32, hull: &Hull) -> f32 {
    let thickness = (hull.max - hull.min).min_element().max(1e-4);
    let area = (hull.volume() / thickness).max(1e-6);
    mass * SHARD_SPEED * (SHARD_AREA / area).powf(1.0 / 7.0)
}

/// How something came apart, for `Context::replace_with_fragments`.
pub(crate) struct Break<'a> {
    pub(crate) point: Vec3,
    /// Velocity the blow gives the small stuff that flies off.
    pub(crate) kick: Vec3,
    pub(crate) crack: Option<(Vec3, f32)>,
    /// Pairs of fragments still joined by whole material.
    pub(crate) joins: &'a [(usize, usize)],
}

impl Break<'_> {
    pub(crate) fn at(point: Vec3) -> Self {
        Break { point, kick: Vec3::ZERO, crack: None, joins: &[] }
    }
}

/// What a material's rubble looks like. Glass edges are drawn in the see-through pass, one at a
/// time and sorted, which thousands of dice would swamp, so theirs is a solid pale green.
fn grain_stuff(destructible: Destructible) -> Material {
    if destructible.is_glass() {
        Material::new(Vec3::new(0.32, 0.40, 0.38), 0.05, 0.0, Surface::Plain)
    } else {
        destructible.inner
    }
}

pub(crate) fn longest_axis(hull: &Hull) -> Vec3 {
    let size = hull.max - hull.min;
    if size.x >= size.y && size.x >= size.z {
        Vec3::X
    } else if size.y >= size.z {
        Vec3::Y
    } else {
        Vec3::Z
    }
}

/// Lamps lit at once.
const MOST_LIGHTS: usize = 12;

/// The most knocks voiced in one step, loudest first. A handful, because they're drowned out by the next anyway.
const MOST_KNOCKS: usize = 3;

/// Settled tiny debris fragments kept in the world before oldest ones are cleared.
const MAX_SETTLED_GRIT: usize = 650;
/// Active tiny debris fragments kept in the world so many broken windows don't overload the solver.
const MAX_PENDING_GRIT: usize = 450;

pub struct Context {
    pub world: World,
    pub renderer: Renderer,
    pub camera: Camera,
    pub sun: Sun,
    pub input: Input,
    pub gore: Gore,
    pub(crate) rubble: Rubble,
    pub(crate) gobbets: Gobbets,
    /// Blood on the soles, hands and whatever else has been in it.
    pub(crate) carried: Vec<crate::prints::Carried>,
    pub(crate) racks: Racks,
    pub objects: Arena<Object>,
    pub humans: Vec<Human>,
    /// People at rest from the simulation, who of `humans` each that's been woken is, and how everyone's drawn from far off.
    pub(crate) puppets: Arena<Puppet>,
    /// Those to be woken as soon as they're made.
    pub(crate) waking: Vec<PuppetId>,
    pub(crate) pictures: crate::built::Pictures,
    pub(crate) squares: crate::squares::Squares,
    pub(crate) woken: HashMap<PuppetId, usize>,
    pub(crate) figures: Figures,
    pub(crate) figure_items: Vec<DrawItem>,
    pub(crate) bones: Vec<Mat4>,
    pub cars: Vec<Car>,
    pub electrics: Vec<Electrics>,
    /// The doors and switches in houses (see `fixtures`).
    pub doors: Vec<HungDoor>,
    pub switches: Vec<Switch>,
    /// Everything there is to pick up.
    pub items: Vec<Item>,
    pub tools: crate::tools::Tools,
    pub(crate) passing: Vec<PassThrough>,
    /// Blunt ends that have just landed on someone, and when each can again.
    pub(crate) thumped: Vec<(BodyHandle, f32)>,
    pub(crate) blooded: Vec<Blooded>,
    pub timings: Timings,
    /// A place on a body for the camera to be drawn from this frame, wherever it's got to by then.
    pub(crate) eyes: Option<(BodyHandle, Vec3)>,
    /// How far from the world's last step but one to its last what's drawn is (see `World::show_part_way`).
    pub(crate) share: f32,
    chase: Option<usize>,
    /// Panels and text for this frame; emptied once it's drawn.
    pub ui: Ui,
    pub lights: Vec<PointLight>,
    /// Places lit by the lamps across their ceilings (see `Room`).
    pub rooms: Vec<Room>,
    /// The same of places that don't stand square, as they would if they did, and how far each is turned about its middle, radians
    /// about y.
    pub turned_rooms: Vec<(Room, f32)>,
    /// Particles and lights for the next frame only, for a game's own effects. Emptied when drawn.
    pub extra_particles: Vec<Particle>,
    pub extra_lights: Vec<PointLight>,
    /// Game time in seconds. Runs slower than real time while `time_scale` is below 1.
    pub time: f32,
    /// 1 is real time, 0.01 is 100x slow motion.
    pub time_scale: f32,
    pub(crate) bullets: Vec<Bullet>,
    /// What every shot has done, latest last (see `ShotRecord`).
    pub shots: Vec<ShotRecord>,
    pub(crate) alarms: VecDeque<Alarm>,
    /// What's been done to people and who knows of it, and where they can be put out of sight.
    pub(crate) knowledge: crate::witness::Knowledge,
    pub(crate) stashes: Vec<crate::stash::Stash>,
    flashes: Vec<Flash>,
    /// Hits on what stands there still to be dealt with, from a step that had its fill of breaking.
    hits_over: Vec<Hit>,
    /// Whether there was more loose about in the last step than there's to be (see `thin_out`).
    crowded: bool,
    blasts: VecDeque<(Vec3, f32)>,
    blast: Option<BlastWork>,
    /// Blasts that have gone off with people near who weren't made yet, and the bodies of everyone who was.
    blasts_felt: Vec<(Vec3, f32, Vec<BodyHandle>)>,
    pending_smashes: VecDeque<carve::Smash>,
    grit_pending: Vec<ObjectId>,
    /// What's drawn of things holed so far this step, which goes to the card once all the holes are made.
    holed: Vec<(ObjectId, MeshData)>,
    grit_settled: VecDeque<ObjectId>,
    glass_cut_cooldown: Vec<(usize, ObjectId, f32)>,
    /// How many times glass has cut anybody this step.
    glass_cuts: u32,
    draw_items: Vec<DrawItem>,
    skin_cache: Vec<BuiltSkin>,
    /// Blood has landed on someone since their skin was last built, and when that was.
    pub(crate) skin_stained: bool,
    /// Which of the renderer's anatomies (see `Renderer::add_anatomy`) is each build's, once someone of it is drawn.
    anatomies: HashMap<Build, u32>,
    restained: f32,
    restain_next: usize,
    pub(crate) seed: u64,
    /// Fixed steps a frame takes however long it really took, or 0 to follow the clock (see `repeat`).
    pub(crate) fixed_steps: u32,
    /// Sixty frames a second and no more, for a run that would take fixed steps otherwise (see `repeat`).
    pub(crate) by_clock: bool,
    /// One step of the world to each of those frames, however long it took: as near the same from run to run as it comes with
    /// work going on beside the game, for timing one build against another.
    pub(crate) steady: bool,
    /// Whether there's a window with frames to keep up, and not only a test that looks at what comes of each step.
    pub(crate) in_play: bool,
    /// When this frame began, and how many wounds have been worked out in it.
    frame_began: Instant,
    pub(crate) wounds_done: u32,
    /// Those a blade has been through that there wasn't time to cut then.
    cuts_waiting: VecDeque<Cut>,
    /// Joints that have come apart and haven't been torn yet: whose, which of their segments, and what it's come away from.
    pub(crate) tears_waiting: VecDeque<(usize, usize, usize)>,
    /// What shots and falls have still to do to whom, in order.
    pub(crate) shots_waiting: VecDeque<(usize, flesh::Unfinished)>,
    /// Dents that haven't been made yet, oldest first.
    dents_waiting: Vec<Dent>,
    /// Broken pieces whose rough faces are being worked out beside the game.
    roughening: Vec<Later<Vec<(ObjectId, MeshData)>>>,
    /// What's been worked out and not put on its piece yet.
    roughened: VecDeque<(ObjectId, MeshData)>,
    /// Loose clothes being worked out, how long it is since the last were begun, and how long since blood last soaked in and ran (s).
    swinging: Option<Later<Vec<Swung>>>,
    swung_for: f32,
    soaked_for: f32,
    window: Arc<Window>,
    cursor_grabbed: bool,
    pub(crate) quit_requested: bool,
    /// Only the windowed game opens an audio device; tests and headless runs leave this empty.
    pub sound: Option<Arc<SoundEngine>>,
    /// How many of each person's injuries have already been heard.
    injuries_heard: Vec<usize>,
}

/// The worst blow one breakable object took during a step.
struct Hit {
    id: ObjectId,
    point: Vec3,
    dir: Vec3,
    impact: f32,
    /// How widely a crushing load was spread, for dents.
    spread: f32,
    /// Closing speed, for glass.
    speed: f32,
    /// Landed on a corner or an edge.
    sharp: bool,
    /// What hit it, and the impulse (N·s) it took to stop it.
    by: Option<(BodyHandle, f32)>,
}

/// Everything pushing on one dentable object during a step.
struct Load {
    id: ObjectId,
    total: f32,
    point: Vec3,
    dir: Vec3,
    min: Vec3,
    max: Vec3,
}

impl Load {
    fn new(id: ObjectId, point: Vec3, dir: Vec3, weight: f32) -> Load {
        Load { id, total: weight, point: point * weight, dir: dir * weight, min: point, max: point }
    }

    fn add(&mut self, point: Vec3, dir: Vec3, weight: f32) {
        self.total += weight;
        self.point += point * weight;
        self.dir += dir * weight;
        self.min = self.min.min(point);
        self.max = self.max.max(point);
    }
}

/// Most pieces that can chip in one physics step (see `step_physics`).
const CHIPS_PER_STEP: usize = 12;
/// The most things that shatter in one step. Breaking one up takes about a millisecond, and in a big
/// smash hundreds are hit at once; the rest are still being hit the step after.
const BREAKS_PER_STEP: usize = 10;
/// How many times its toughness a blow has to be to burst something to bits rather than split it.
const BURST: f32 = 3.5;
/// The share of its toughness a blow has to reach to crack a stone rather than just flake it.
const CRACKS_AT: f32 = 0.6;

/// What something has to bring to each square meter it lands on to go through a limb, J/m². Skin gives at 0.1 to 0.4
/// MJ/m²; this is a guess at what it takes to get through the muscle and bone as well.
const THROUGH_FLESH: f32 = 1.2e6;

/// Collision groups for people something's going through, one each.
const THROUGH_GROUP: u32 = 0x4000_0000;

/// Past this scaled distance (m/kg^(1/3)) a blast is down to about 10 kPa, enough to break windows and
/// little else.
const BLAST_REACH: f32 = 10.0;

/// A blast of `charge` kg of TNT at `distance` m, on a face turned to it: the reflected overpressure
/// (kPa) and impulse per area (Pa·s), or nothing past `BLAST_REACH`. See `blast_on`.
fn blast_wave(distance: f32, charge: f32) -> Option<(f32, f32)> {
    const AIR: f32 = 101.3;
    let scaled = (distance / charge.cbrt()).max(0.3);
    if scaled > BLAST_REACH {
        return None;
    }
    let side_on = 1772.0 / scaled.powi(3) - 114.0 / scaled.powi(2) + 108.0 / scaled;
    let reflected = 2.0 + 6.0 * side_on / (side_on + 7.0 * AIR);
    Some((side_on * reflected, 180.0 * charge.cbrt() / scaled * reflected))
}

/// Where the time goes, in seconds summed over `frames`: people (their bodies, muscles and balance),
/// the physics step, what a step does after it (bullets, breaking things), rebuilding skin, and
/// drawing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timings {
    pub people: f32,
    /// Puppets, their steps and their drawing (see `puppet`).
    pub puppets: f32,
    /// Blood in the air, on floors and on walls.
    pub blood: f32,
    pub physics: f32,
    pub damage: f32,
    pub skin: f32,
    pub health: f32,
    /// What the game itself did in its `update` and after the world's steps.
    pub game: f32,
    /// Working out what there is to draw, and where, before any of it's drawn.
    pub gather: f32,
    /// Having squares of the town come and go.
    pub squares: f32,
    pub draw: f32,
    /// Of the drawing, how long it waited on the window: for the card to catch up, and for the window to take the
    /// picture, which costs a hidden window several milliseconds a frame.
    pub waiting: f32,
    pub frames: u32,
    pub frame_time: f32,
    /// How long frames took with neither the wait for the window in them nor the one for the next frame to be due.
    pub busy: f32,
    pub slowest_frame: f32,
    pub soak: f32,
    pub slowest_soak: f32,
    /// How long the world stood still while wounds were worked out.
    pub stopped: f32,
    /// Physics steps taken, and game time dropped because there wasn't time for more.
    pub steps: u32,
    pub behind: f32,
    /// What the physics steps themselves went on, since the world was made.
    pub stepping: glengine_physics::StepTimes,
}

impl Timings {
    /// Each, in milliseconds a frame.
    pub fn report(&self) -> String {
        let per = |s: f32| s * 1000.0 / self.frames.max(1) as f32;
        let s = &self.stepping;
        let step = |seconds: f32| seconds * 1000.0 / s.steps.max(1) as f32;
        let each = |count: u64| count / s.steps.max(1) as u64;
        format!(
            "a frame: people {:.1} ms, puppets {:.2}, physics {:.1}, bullets and breaking {:.1}, blood {:.1}, skin {:.1}, health {:.1}, drawing {:.1} (waiting on the window {:.1})

             a physics step: waking {:.2} ms, contacts {:.2}, setting up {:.2}, solving {:.2}, after {:.2}, with {} bodies awake, {} contacts and {} joints",
            per(self.people),
            per(self.puppets),
            per(self.physics),
            per(self.damage),
            per(self.blood),
            per(self.skin),
            per(self.health),
            per(self.draw),
            per(self.waiting),
            step(s.waking),
            step(s.contacts),
            step(s.setup),
            step(s.solve),
            step(s.after),
            each(s.awake),
            each(s.manifolds),
            each(s.joints)
        )
    }
}

/// A garment as it hangs a moment on, worked out beside the game (see `Context::swing`).
pub(crate) struct Swung {
    object: ObjectId,
    changes: u32,
    mesh: MeshData,
    hangs: Arc<Hangs>,
}

/// A person's skin as last built: their mesh, how many pieces they were in, and which a joint held.
type BuiltSkin = (ObjectId, usize, Vec<(usize, usize)>);

/// A person whose skin needs building again, and which pairs of their pieces a joint still holds.
type SkinJob = (usize, Vec<(usize, usize)>);

/// How often blood landing on people's skin is shown, seconds. Each time, one person's whole skin is drawn again, about
/// 25 ms of work on the laptop, so four times a second is as often as it's worth.
const RESTAIN_EVERY: f32 = 0.25;

/// What a blast does to one body: which way it pushes, the impulse (N·s), where on the body, and the
/// overpressure on its face (kPa).
struct Blast {
    dir: Vec3,
    impulse: f32,
    at: Vec3,
    overpressure: f32,
}

/// What the pieces of something broken look like.
#[derive(Clone)]
struct BrokenLook {
    destructible: Destructible,
    material: Material,
    mortar: Option<(Material, [bool; 6])>,
    bleeds: bool,
    detail_origin: Vec3,
    seed: u64,
    /// See `Object::seen`.
    seen: Option<(Arc<MeshData>, Vec3)>,
}

impl BrokenLook {
    /// Whether they take longer to make than to break: clumps of toughened glass and anything that breaks rough.
    fn is_slow(&self) -> bool {
        self.bleeds || self.destructible.strength > 0.0 || matches!(self.destructible.failure, Failure::Dice { .. })
    }

    fn showing(hull: &Hull, hidden: &[usize]) -> Hull {
        let mut visible = Hull::clone(hull);
        if !hidden.is_empty() {
            visible.faces = hull.faces.iter().enumerate().filter(|(f, _)| !hidden.contains(f)).map(|(_, face)| face.clone()).collect();
        }
        visible
    }

    /// What a side of piece `i`, which is at `offset` in what it broke from, is faced with.
    fn paint(&self, i: usize, hull: &Hull, offset: Vec3, face: &glengine_physics::Face) -> Material {
        if let Some((seen, from)) = self.seen.as_ref().filter(|_| !face.interior) {
            let middle = face.indices.iter().map(|&k| hull.vertices[k as usize]).sum::<Vec3>() / face.indices.len() as f32;
            if let Some(corners) = seen_at(seen, *from + offset + middle, face.normal) {
                return corners[0].material();
            }
        }
        match self.mortar {
            _ if face.interior => self.destructible.inner,
            // mortar comes away with about half the faces it was on
            Some((mortar, bedded)) if bedded[box_face(face.normal)] => {
                if (self.seed ^ i as u64 ^ box_face(face.normal) as u64).is_multiple_of(2) { mortar.broken() } else { self.material }
            }
            _ => self.material,
        }
    }

    /// Piece `i` cut to shape and no more, with the faces it's joined to another piece by, `hidden`, left off.
    fn plain(&self, i: usize, hull: &Hull, hidden: &[usize], offset: Vec3) -> MeshData {
        self.printed(hull_mesh_with(&Self::showing(hull, hidden), |face| self.paint(i, hull, offset, face)), offset)
    }

    fn printed(&self, mut mesh: MeshData, offset: Vec3) -> MeshData {
        if let Some((seen, from)) = &self.seen {
            print_on(&mut mesh, seen, *from + offset);
        }
        mesh
    }

    /// The same as it is, and the key it's shared by if it's a plain box.
    fn mesh(&self, i: usize, hull: &Hull, hidden: &[usize], offset: Vec3) -> (Option<u64>, MeshData) {
        let visible = Self::showing(hull, hidden);
        let paint = |face: &glengine_physics::Face| self.paint(i, hull, offset, face);
        let destructible = &self.destructible;
        // clumps of toughened glass are crazed right through, and stone, brick and wood break rough
        if self.bleeds {
            // torn flesh has no flat faces or corners
            (None, lump(&visible, self.seed as u32 ^ i as u32))
        } else if let Failure::Dice { cell } = destructible.failure {
            (None, crazed_mesh(&visible, cell * 1.7, self.seed ^ i as u64, self.material, destructible.inner))
        } else if destructible.strength > 0.0 {
            let fibers = (destructible.grain == Grain::Long).then(|| longest_axis(hull));
            (None, self.printed(broken_mesh(&visible, self.detail_origin + offset, fibers, paint), offset))
        } else if hidden.is_empty() && is_axis_box(&visible) && visible.faces.iter().all(|f| f.interior) {
            (Some(hash_key(&(5u8, q3(visible.min), q3(visible.max), mat_bits(destructible.inner)))), hull_mesh_with(&visible, paint))
        } else {
            (None, self.printed(hull_mesh_with(&visible, paint), offset))
        }
    }
}

/// A blade's sweep through one person: its edge as it began and where that got to, in the world, and the way it went.
struct Cut {
    human: usize,
    edge: [Vec3; 2],
    stopped: [Vec3; 2],
    dir: Vec3,
    force: f32,
    by: Option<usize>,
    /// One of their bodies near it, and where that was when it went through, if it's had to wait.
    on: Option<(BodyHandle, Mat4)>,
    clangs: bool,
    notch: Option<Vec3>,
    /// Which of their pieces it's still to go through, if there wasn't time for all of them at once.
    left: Option<Range<usize>>,
}

/// The object a body belongs to.
/// What `each` gives of every one of `items`, shared out between threads unless there are so `few` that waiting for the last thread
/// takes longer.
fn through<T: Sync, R: Send, I: IntoIterator<Item = R>>(items: &[T], few: usize, each: impl Fn(&T) -> I + Sync + Send) -> Vec<R> {
    if items.len() < few { items.iter().flat_map(each).collect() } else { items.par_iter().flat_map_iter(each).collect() }
}

fn object_on<'a>(world: &World, objects: &'a Arena<Object>, body: BodyHandle) -> Option<&'a Object> {
    objects.get(ObjectId::from_bits(world.body(body)?.user_data)).filter(|object| object.body == Some(body))
}

/// What a blast of `charge` kg at `center` does to one body: the side-on overpressure where it
/// is (Mills 1987, from the Kingery-Bulmash curves), raised by reflection off the faces turned
/// to it (Rankine-Hugoniot for air), the impulse per area of the positive phase, about
/// 180·W^(1/3)/Z Pa·s, and that over the area it shows the blast. Something between it and the
/// charge shields it to the tenth that diffracts round.
fn blast_on(world: &World, objects: &Arena<Object>, handle: BodyHandle, center: Vec3, charge: f32) -> Option<Blast> {
    let body = world.body(handle)?;
    // a block of a building can be thirty metres long: it's what's nearest that takes it, and a metre or so of that
    let built = object_on(world, objects, handle).is_some_and(|o| o.built.is_some());
    let nearest = match &body.shape {
        Shape::Hull(hull) if built => body.to_world(body.to_local(center).clamp(hull.min, hull.max)),
        _ => body.position,
    };
    let to = nearest - center;
    let distance = to.length();
    let (overpressure, mut per_area) = blast_wave(distance, charge)?;
    let dir = to.normalize_or(Vec3::Y);
    if distance > 0.05 {
        if let Some(hit) = world.raycast(center, dir, distance + 0.25) {
            let glass = object_on(world, objects, hit.body).and_then(|o| o.destructible).is_some_and(|d| d.is_glass());
            if hit.body != handle && hit.distance + 0.18 < distance && !glass {
                per_area *= 0.1;
            }
        }
    }
    let (area, middle) = body.area_facing(-dir);
    if built {
        const TAKES: f32 = 1.5;
        return Some(Blast { dir, impulse: per_area * area.min(TAKES), at: nearest, overpressure });
    }
    Some(Blast { dir, impulse: per_area * area, at: body.to_world(middle), overpressure })
}

/// A dent to be made in a sheet, in the sheet's own space.
struct Dent {
    id: ObjectId,
    point: Vec3,
    dir: Vec3,
    depth: f32,
    radius: f32,
    seed: u32,
}

struct BlastWork {
    /// The bodies of everyone who was made when it went off, if there were others near who weren't; and whether it's them it's for.
    known: Option<Vec<BodyHandle>>,
    people: bool,
    center: Vec3,
    charge: f32,
    reach: f32,
    loads: std::vec::IntoIter<(BodyHandle, Blast)>,
    breaks_left: usize,
    chips_left: usize,
    smash: Option<carve::Smash>,
}

impl Context {
    fn bruise_human(&mut self, id: ObjectId, point: Vec3, impact: f32) {
        let Some(human) = self.human_of(id) else { return };
        let Some(k) = self.humans[human].flesh.pieces.iter().position(|p| p.object == id) else { return };
        let Some(body) = self.objects.get(id).and_then(|o| o.body).and_then(|b| self.world.body(b)) else { return };
        let rest = self.humans[human].flesh.to_rest(k, body, point);
        let toughness = self.objects.get(id).and_then(|o| o.destructible).map_or(70.0, |d| d.toughness);
        // Estimate: a quarter of the force that breaks a flesh piece leaves a visible bruise.
        let amount = (impact / toughness * 0.9).clamp(0.04, 0.8);
        self.humans[human].flesh.bruise(k, rest, amount);
        if impact >= toughness * 0.35 {
            let segment = self.humans[human].flesh.pieces[k].segment;
            let skin = self.humans[human].skin_of(segment);
            self.humans[human].injure(skin, Harm::Bruised, self.time);
        }
    }

    pub(crate) fn new(window: Arc<Window>) -> Self {
        let renderer = Renderer::new(window.clone());
        Self {
            world: World::new(),
            renderer,
            camera: Camera::default(),
            sun: Sun::default(),
            input: Input::default(),
            gore: Gore::default(),
            rubble: Rubble::default(),
            gobbets: Gobbets::default(),
            carried: Vec::new(),
            racks: Racks::default(),
            objects: Arena::new(),
            humans: Vec::new(),
            knowledge: Default::default(),
            stashes: Vec::new(),
            puppets: Arena::new(),
            waking: Vec::new(),
            pictures: Default::default(),
            squares: Default::default(),
            woken: HashMap::default(),
            figures: Figures::default(),
            figure_items: Vec::new(),
            bones: Vec::new(),
            cars: Vec::new(),
            electrics: Vec::new(),
            doors: Vec::new(),
            switches: Vec::new(),
            items: Vec::new(),
            tools: Default::default(),
            passing: Vec::new(),
            thumped: Vec::new(),
            blooded: Vec::new(),
            timings: Timings::default(),
            eyes: None,
            share: 1.0,
            chase: None,
            ui: Ui::default(),
            lights: Vec::new(),
            rooms: Vec::new(),
            turned_rooms: Vec::new(),
            extra_particles: Vec::new(),
            extra_lights: Vec::new(),
            time: 0.0,
            time_scale: 1.0,
            bullets: Vec::new(),
            shots: Vec::new(),
            alarms: VecDeque::new(),
            flashes: Vec::new(),
            hits_over: Vec::new(),
            crowded: false,
            blasts: VecDeque::new(),
            blast: None,
            blasts_felt: Vec::new(),
            pending_smashes: VecDeque::new(),
            grit_pending: Vec::new(),
            holed: Vec::new(),
            grit_settled: VecDeque::new(),
            glass_cut_cooldown: Vec::new(),
            glass_cuts: 0,
            draw_items: Vec::new(),
            skin_cache: Vec::new(),
            skin_stained: false,
            anatomies: HashMap::default(),
            restained: 0.0,
            restain_next: 0,
            // nothing breaks the same way twice, from one game to the next either
            seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.as_nanos() as u64),
            fixed_steps: 0,
            by_clock: false,
            steady: false,
            in_play: false,
            frame_began: Instant::now(),
            wounds_done: 0,
            cuts_waiting: VecDeque::new(),
            tears_waiting: VecDeque::new(),
            shots_waiting: VecDeque::new(),
            dents_waiting: Vec::new(),
            roughening: Vec::new(),
            roughened: VecDeque::new(),
            swinging: None,
            swung_for: 0.0,
            soaked_for: 0.0,
            window,
            cursor_grabbed: false,
            quit_requested: false,
            sound: None,
            injuries_heard: Vec::new(),
        }
    }

    /// Plays a sound at a point in the world; does nothing without an audio device.
    pub fn play_sound(&self, kind: SoundKind, at: Vec3, volume: f32) {
        if let Some(sound) = &self.sound {
            sound.play(kind, at, volume);
        }
    }

    pub fn quit(&mut self) {
        self.quit_requested = true;
    }

    /// Advances people and their wounds without moving the world, for fixed-time capture modes. The blood they've
    /// lost ages with them, on the ground and on their skin.
    pub fn skip_time(&mut self, seconds: f32) {
        let mut left = seconds.max(0.0);
        while left > 0.0 {
            let dt = left.min(FIXED_DT);
            self.time += dt;
            human::step(self, dt);
            left -= dt;
        }
        self.gore.skip(seconds.max(0.0));
        for human in &mut self.humans {
            human.flesh.dry_blood(seconds.max(0.0));
            self.skin_stained |= human.flesh.stained;
        }
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    /// Goes on as if the mouse were grabbed, without touching the real one: for a script that plays the game out of sight.
    pub fn pretend_grabbed(&mut self) {
        self.cursor_grabbed = true;
    }

    pub fn cursor_grabbed(&self) -> bool {
        self.cursor_grabbed
    }

    pub fn grab_cursor(&mut self, grab: bool) {
        let mode = if grab { CursorGrabMode::Locked } else { CursorGrabMode::None };
        // Windows has no Locked mode; Confined plus raw mouse motion behaves the same for us
        let ok = self.window.set_cursor_grab(mode).or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined)).is_ok();
        self.window.set_cursor_visible(!grab);
        self.cursor_grabbed = grab && ok;
    }

    /// Makes a run the same every time, for pictures and timings that are compared: chance starts from `seed`
    /// instead of the clock, every frame is `steps` fixed steps of the world however long it really took, and a
    /// blast is worked out in the frame it goes off instead of as much as fits in one.
    ///
    /// With `GLENGINE_CLOCK` set the run goes by the clock after all, at 60 frames a second or as near as it gets, and
    /// takes no pictures: how long its frames are is then how long they'd be in play. Set to `pictures` it does take them, for how
    /// things look that are only seen in play, and to `steady` it takes one step a frame, for builds to be compared by.
    pub fn repeat(&mut self, seed: u64, steps: u32) {
        self.seed = seed;
        let clock = std::env::var("GLENGINE_CLOCK");
        self.by_clock = clock.is_ok();
        self.steady = clock.as_deref().is_ok_and(|with| with.contains("steady"));
        self.renderer.takes_pictures = clock.is_ok_and(|with| with.contains("pictures")) || !self.by_clock;
        self.fixed_steps = if self.by_clock { 0 } else { steps };
    }

    /// A frame begins.
    pub(crate) fn begin_frame(&mut self) {
        (self.frame_began, self.wounds_done) = (Instant::now(), 0);
    }

    /// Whether the next wound has to wait for the next frame: there's always time for one, and for as many more as can be begun
    /// before 2 ms of the frame have gone. A blade through six people at once, or a charge of shot, took a fifth of
    /// a second of one frame.
    pub(crate) fn wounds_wait(&self) -> bool {
        const TIME: Duration = Duration::from_millis(2);
        self.can_wait() && self.wounds_done > 0 && self.frame_began.elapsed() > TIME
    }

    /// Whether what can be done over the next few frames may be.
    pub(crate) fn can_wait(&self) -> bool {
        self.in_play && self.fixed_steps == 0
    }

    pub(crate) fn next_seed(&mut self) -> u64 {
        self.seed = self.seed.wrapping_add(0x9E37_79B9);
        self.seed
    }

    /// Adds a body with a mesh generated from its shape.
    pub fn spawn(&mut self, body: Body, material: Material) -> ObjectId {
        let mesh = self.mesh_of(&body, material);
        self.spawn_with_mesh_id(body, mesh, material)
    }

    /// What a body's shape is drawn as.
    pub(crate) fn mesh_of(&mut self, body: &Body, material: Material) -> MeshId {
        match &body.shape {
            Shape::Hull(hull) => {
                if is_axis_box(hull) && hull.faces.iter().all(|f| !f.interior) {
                    let key = hash_key(&(3u8, q3(hull.min), q3(hull.max), mat_bits(material)));
                    self.renderer.create_shared_mesh(key, || hull_mesh(hull, material, material))
                } else {
                    self.renderer.create_mesh(&hull_mesh(hull, material, material))
                }
            }
            Shape::Sphere { radius } => {
                let r = *radius;
                let key = hash_key(&(2u8, q(r), mat_bits(material)));
                self.renderer.create_shared_mesh(key, || MeshData::sphere(r, 24, 16, material))
            }
            Shape::Plane => {
                let key = hash_key(&(1u8, mat_bits(material)));
                self.renderer.create_shared_mesh(key, || MeshData::ground(500.0, material))
            }
        }
    }

    /// Takes a person's skin as already built for someone whose pieces are held together by `joined`.
    pub(crate) fn skin_as_built(&mut self, mesh: ObjectId, joined: Vec<(usize, usize)>) {
        self.skin_cache.push((mesh, 16, joined));
    }

    /// Notes what a person's skin has just been drawn for: how many pieces they're in and which a joint held.
    pub(crate) fn skin_drawn(&mut self, mesh: ObjectId, pieces: usize, joined: Vec<(usize, usize)>) {
        let entry = (mesh, pieces, joined);
        match self.skin_cache.iter_mut().find(|c| c.0 == mesh) {
            Some(cached) => *cached = entry,
            None => self.skin_cache.push(entry),
        }
    }

    pub(crate) fn forget_skin(&mut self, mesh: ObjectId) {
        self.skin_cache.retain(|c| c.0 != mesh);
    }

    /// Which of the renderer's anatomies shows inside someone of `build`, added the first time one is drawn.
    pub(crate) fn anatomy_of(&mut self, build: &Build) -> u32 {
        if let Some(&id) = self.anatomies.get(build) {
            return id;
        }
        let id = self.renderer.add_anatomy(&flesh::Template::of(build).insides.anatomy);
        self.anatomies.insert(*build, id);
        id
    }

    pub fn spawn_with_mesh(&mut self, body: Body, mesh: MeshData, material: Material) -> ObjectId {
        let mesh = self.renderer.create_mesh(&mesh);
        self.spawn_with_mesh_id(body, mesh, material)
    }

    pub fn spawn_with_mesh_id(&mut self, body: Body, mesh: MeshId, material: Material) -> ObjectId {
        let handle = self.world.add_body(body);
        let id = self.objects.insert(Object::new(mesh, Some(handle), material));
        self.world.set_user_data(handle, id.to_bits());
        id
    }

    /// Something that's only drawn, `build` being worked out for the first with its `key` and shared by the rest.
    pub fn spawn_drawn(&mut self, key: u64, transform: Mat4, build: impl FnOnce() -> MeshData) -> ObjectId {
        let mesh = self.renderer.create_shared_scenery(key, build);
        self.objects.insert(Object { transform, ..Object::new(mesh, None, Material::CONCRETE) })
    }

    /// Something solid that's drawn as part of something else.
    pub fn spawn_unseen(&mut self, body: Body, substance: Substance) -> ObjectId {
        let id = self.unseen_object(substance);
        let handle = self.world.add_body(body);
        self.world.set_user_data(handle, id.to_bits());
        self.objects.get_mut(id).unwrap().body = Some(handle);
        id
    }

    /// The same with no body yet.
    pub(crate) fn unseen_object(&mut self, substance: Substance) -> ObjectId {
        let nothing = self.renderer.create_shared_mesh(0x5011D, MeshData::default);
        self.objects.insert(Object { substance: Some(substance), ..Object::new(nothing, None, Material::CONCRETE) })
    }

    pub fn spawn_destructible(&mut self, body: Body, material: Material, destructible: Destructible) -> ObjectId {
        let dent = match (&body.shape, destructible.failure) {
            (Shape::Hull(hull), Failure::Dent { .. }) => Some(Box::new(DentMesh::new(hull, material, destructible.inner, 0.1))),
            _ => None,
        };
        let id = match &dent {
            Some(d) => self.spawn_with_mesh(body, d.mesh.clone(), material),
            None => self.spawn(body, material),
        };
        let object = self.objects.get_mut(id).unwrap();
        object.destructible = Some(destructible);
        object.bleeds = destructible.inner.surface == Surface::Flesh;
        object.dent = dent;
        id
    }

    /// Draws an object with its edges rounded off to `radius` m. What it collides with stays sharp.
    pub fn round_off(&mut self, id: ObjectId, radius: f32) {
        let Some(object) = self.objects.get_mut(id).filter(|o| o.dent.is_none()) else { return };
        let Some(Shape::Hull(hull)) = object.body.and_then(|b| self.world.body(b)).map(|b| &b.shape) else { return };
        let material = object.material;
        let key = hash_key(&(6u8, q(radius), hull.vertices.iter().map(|&v| q3(v)).collect::<Vec<_>>(), mat_bits(material)));
        self.renderer.remove_mesh(object.mesh);
        object.mesh = self.renderer.create_shared_mesh(key, || rounded_hull(hull, radius, material));
    }

    /// Draws an object as `mesh`, in its own space, instead of as what it collides with.
    pub fn set_look(&mut self, id: ObjectId, mesh: &MeshData) {
        let Some(object) = self.objects.get_mut(id) else { return };
        self.renderer.remove_mesh(object.mesh);
        object.mesh = self.renderer.create_mesh(mesh);
    }

    /// Makes a bullet hole, given in world space, in how an object's drawn. False if it can't be.
    pub(crate) fn pierce(&mut self, id: ObjectId, hole: Hole) -> bool {
        let seed = self.next_seed() as u32;
        let Some(object) = self.objects.get_mut(id) else { return false };
        let Some(body) = object.body.and_then(|b| self.world.body(b)) else { return false };
        let into = body.rotation.inverse();
        let hole = Hole { at: body.to_local(hole.at), dir: into * hole.dir, grain: (into * hole.grain.0, hole.grain.1), ..hole };
        if let Some(dent) = object.dent.as_mut() {
            let done = dent.pierce(&hole, seed);
            if done {
                self.renderer.update_mesh(object.mesh, &dent.mesh);
            }
            return done;
        }
        // a shotgun puts a dozen holes in one wall in a step, and the card needs the mesh only once
        let held = match self.holed.iter().position(|h| h.0 == id) {
            Some(i) => i,
            None => {
                let Some(mesh) = self.renderer.mesh_data(object.mesh) else { return false };
                self.holed.push((id, mesh));
                self.holed.len() - 1
            }
        };
        let mesh = &mut self.holed[held].1;
        let mut faces = vec![0; mesh.vertices.len()];
        crate::holes::pierce(mesh, &mut faces, &hole, seed)
    }

    /// Draws what holes have been made in things since the last time.
    pub(crate) fn show_holes(&mut self) {
        for (id, mesh) in std::mem::take(&mut self.holed) {
            self.set_look(id, &mesh);
        }
    }

    /// Bends a dentable object's surface to a shape, `to` in its own space, and adds `more` to it.
    pub(crate) fn shape_panel(&mut self, id: ObjectId, to: impl Fn(Vec3) -> Vec3, more: &MeshData) {
        let Some(object) = self.objects.get_mut(id) else { return };
        let Some(dent) = object.dent.as_mut() else { return };
        dent.dress(more);
        dent.shape(to);
        self.renderer.update_mesh(object.mesh, &dent.mesh);
    }

    /// A brick or stone bedded in `mortar` on the faces marked in `bedded` (see
    /// `meshing::box_face`). The mortar shows in the joints and stays stuck to it if it breaks
    /// away. The body's shape is its whole slot, mortar included.
    pub fn spawn_masonry(&mut self, body: Body, material: Material, destructible: Destructible, mortar: Material, bedded: [bool; 6]) -> ObjectId {
        let Shape::Hull(hull) = &body.shape else { return self.spawn_destructible(body, material, destructible) };
        let slot = (hull.max - hull.min) * 0.5;
        let key = hash_key(&(4u8, q3(slot), bedded, mat_bits(material), mat_bits(mortar)));
        let mesh = if is_axis_box(hull) {
            self.renderer.create_shared_mesh(key, || masonry_mesh(slot, bedded, 0.01, material, mortar))
        } else {
            self.renderer.create_mesh(&hull_mesh(hull, material, mortar))
        };
        // each unit samples its own patch of the surface pattern, so no two look alike
        let detail_origin = body.position * 3.7;
        let id = self.spawn_with_mesh_id(body, mesh, material);
        let object = self.objects.get_mut(id).unwrap();
        object.detail_origin = detail_origin;
        object.destructible = Some(destructible);
        object.mortar = Some((mortar, bedded));
        id
    }

    /// Adds collision under a separately batched road mesh. Grip scales tire force,
    /// and looseness increases rolling resistance and reduces cornering stiffness.
    pub fn spawn_road_surface(&mut self, body: Body, grip: f32, looseness: f32) -> ObjectId {
        let mesh = self.renderer.create_shared_mesh(hash_key(&0u8), MeshData::default);
        let id = self.spawn_with_mesh_id(body, mesh, Material::CONCRETE);
        self.objects.get_mut(id).unwrap().tire_surface = Some((grip, looseness));
        id
    }

    /// Render-only geometry.
    pub fn spawn_mesh(&mut self, mesh: &MeshData, transform: Mat4) -> ObjectId {
        let mesh = self.renderer.create_scenery(mesh);
        let mut object = Object::new(mesh, None, Material::CONCRETE);
        object.transform = transform;
        self.objects.insert(object)
    }

    /// The same of a mesh the card has already, out of sight until something shows it.
    pub(crate) fn spawn_made(&mut self, mesh: MadeMesh) -> ObjectId {
        let mesh = self.renderer.place_mesh(mesh);
        self.objects.insert(Object { hidden: true, ..Object::new(mesh, None, Material::CONCRETE) })
    }

    pub fn despawn(&mut self, id: ObjectId) {
        if let Some(object) = self.objects.remove(id) {
            self.renderer.remove_mesh(object.mesh);
            if let Some(body) = object.body {
                self.world.remove_body(body);
            }
        }
    }

    pub fn clear(&mut self) {
        crate::squares::forget(self);
        let ids: Vec<ObjectId> = self.objects.iter().map(|(id, _)| id).collect();
        for id in ids {
            self.despawn(id);
        }
        let leftovers: Vec<_> = self.world.bodies().map(|(h, _)| h).collect();
        for body in leftovers {
            self.world.remove_body(body);
        }
        self.world.take_broken_joints();
        self.puppets = Arena::new();
        self.waking.clear();
        self.pictures = Default::default();
        self.woken.clear();
        self.figures.clear(&mut self.renderer);
        self.humans.iter_mut().for_each(|human| human.afar.forget(&mut self.renderer));
        self.humans.clear();
        self.renderer.forget_prints();
        self.knowledge = Default::default();
        self.stashes.clear();
        self.cars.clear();
        self.electrics.clear();
        self.doors.clear();
        self.switches.clear();
        self.items.clear();
        self.tools.clear();
        self.passing.clear();
        self.thumped.clear();
        self.blooded.clear();
        self.gore.clear();
        self.rubble.clear();
        self.gobbets.clear();
        self.carried.clear();
        self.racks.clear(&mut self.renderer);
        self.rooms.clear();
        self.turned_rooms.clear();
        self.bullets.clear();
        self.shots.clear();
        self.alarms.clear();
        self.flashes.clear();
        self.blasts.clear();
        self.blast = None;
        self.blasts_felt.clear();
        self.hits_over.clear();
        self.pending_smashes.clear();
        self.cuts_waiting.clear();
        self.tears_waiting.clear();
        self.shots_waiting.clear();
        self.dents_waiting.clear();
        self.roughening.clear();
        self.roughened.clear();
        self.swinging = None;
        self.grit_pending.clear();
        self.grit_settled.clear();
        self.glass_cut_cooldown.clear();
        self.skin_cache.clear();
        self.eyes = None;
        self.chase = None;
        self.skin_stained = false;
        self.restain_next = 0;
    }

    /// Whether `body` is part of a wall, a car, a cupboard or the like, made one stiff thing: as hard to shift as the whole of it.
    /// A sledgehammer's one as well, and the heaviest tool there is.
    pub(crate) fn in_something_built(&self, body: BodyHandle) -> bool {
        const HEAVIEST_TOOL: f32 = 6.0;
        self.world.group_of(body).and_then(|g| self.world.group(g)).is_some_and(|g| g.mass() > HEAVIEST_TOOL)
    }

    pub fn object_of(&self, body: BodyHandle) -> Option<ObjectId> {
        let id = ObjectId::from_bits(self.world.body(body)?.user_data);
        (self.objects.get(id)?.body == Some(body)).then_some(id)
    }

    pub(crate) fn human_of(&self, id: ObjectId) -> Option<usize> {
        // rays and contacts ask it of everything they meet, and hardly any of that's part of anybody
        self.objects.get(id).filter(|o| o.bleeds)?;
        self.humans.iter().position(|h| h.parts.contains(&id))
    }

    /// Drops every muscle in a person so they go down like a sack.
    pub fn knock_out(&mut self, human: usize) {
        /// How far a slack hip lies turned out, rad, and what its ligaments and the weight of the foot turn it with,
        /// N·m: what makes the feet of anyone lying on their back fall apart. The torque's a guess.
        const TURNED_OUT: f32 = 0.6;
        const TURNS: f32 = 2.5;
        let Some(h) = self.humans.get_mut(human) else { return };
        if h.limp {
            return;
        }
        h.limp = true;
        for (i, joint) in h.joints.clone().into_iter().enumerate() {
            match i {
                human::LEFT | human::RIGHT => self.world.drive(joint, Quat::from_rotation_y(if i == human::LEFT { TURNED_OUT } else { -TURNED_OUT }), [TURNS; 2]),
                _ => self.world.set_muscle(joint, 0.0),
            }
        }
    }

    pub(crate) fn alarm(&mut self, kind: AlarmKind, by: Option<usize>, at: Vec3) {
        let number = self.alarms.back().map_or(1, |last| last.number + 1);
        if self.alarms.len() == 128 {
            self.alarms.pop_front();
        }
        self.alarms.push_back(Alarm { number, kind, by, at, time: self.time });
        if let (AlarmKind::Cry, Some(h)) = (kind, by) {
            let pain = self.humans.get(h).map_or(0.0, |h| h.mind.pain);
            // each person keeps their own voice: 0.8 to 1.2 of the usual pitch
            self.play_sound(SoundKind::PainVocal { pitch: 0.8 + 0.1 * (h % 5) as f32, severe: pain >= 0.5 }, at, (0.45 + 0.5 * pain).clamp(0.45, 1.2));
        }
    }

    /// Short-lived point light for muzzle flashes and explosions.
    pub fn flash(&mut self, position: Vec3, color: Vec3, intensity: f32, radius: f32, duration: f32) {
        self.flashes.push(Flash { light: PointLight { position, radius, color, intensity }, life: duration, duration });
    }

    /// A blade whose edge sweeps from `edge` to `swept_to` (world space) with `force` N·s behind it.
    /// It cuts the flesh it passes through and breaks bone it's strong enough for; bone it isn't
    /// stops it there. Returns whether it got all the way through.
    pub fn slash(&mut self, edge: [Vec3; 2], swept_to: [Vec3; 2], force: f32) -> bool {
        self.strike(edge, swept_to, force, None)
    }

    /// A blade swung at people, its edge at `edge` and heading for `swept_to`, with `energy` J in it and `force`
    /// N·s behind it. Where `slash` is told how far the edge went, this finds out: as far as the energy takes it
    /// through what it meets from the skin on (see `flesh::blade_reach`), so the same swing is a scratch with a
    /// joule in it and a limb off with three hundred. Returns whether it got to the end of the sweep.
    pub fn chop(&mut self, edge: [Vec3; 2], swept_to: [Vec3; 2], energy: f32, force: f32) -> bool {
        self.wake_along((edge[0] + edge[1]) * 0.5, (swept_to[0] + swept_to[1]) * 0.5, edge[0].distance(edge[1]) * 0.5 + 0.5);
        let (_, reach, _) = flesh::blade_reach(self, edge, swept_to, energy, None);
        let stopped = [0, 1].map(|i| edge[i].lerp(swept_to[i], reach));
        self.strike(edge, stopped, force, None) && reach >= 1.0
    }

    /// A sharp edge lying on people from one end of `edge` to the other and pushed `toward` them (a unit vector)
    /// with `per_mm` N on each millimeter of it, counted as if pressed straight in: one drawn along itself cuts
    /// as if it had three times as much on it (see `flesh::edge_depth`). Returns how deep it cut, m.
    pub fn press_edge(&mut self, edge: [Vec3; 2], toward: Vec3, per_mm: f32) -> f32 {
        self.wake_along(edge[0], edge[1], 0.5);
        (0..self.humans.len()).map(|h| flesh::press(self, h, edge, toward, per_mm, -1.0)).fold(0.0, f32::max)
    }

    /// The same as `slash`, but the person swinging it, `by`, is out of its way.
    pub(crate) fn strike(&mut self, edge: [Vec3; 2], swept_to: [Vec3; 2], force: f32, by: Option<usize>) -> bool {
        self.wake_along((edge[0] + edge[1]) * 0.5, (swept_to[0] + swept_to[1]) * 0.5, edge[0].distance(edge[1]) * 0.5 + 0.5);
        // bone first, since that's what decides how far the blade gets
        let stops: Vec<(f32, Option<Vec3>)> = (0..self.humans.len()).map(|h| if by == Some(h) { (1.0, None) } else { flesh::bone_stop(self, h, edge, swept_to, force) }).collect();
        let reach = stops.iter().map(|s| s.0).fold(1.0f32, f32::min);
        let stopped = [edge[0].lerp(swept_to[0], reach), edge[1].lerp(swept_to[1], reach)];
        let dir = ((swept_to[0] + swept_to[1]) - (edge[0] + edge[1])).normalize_or(Vec3::Y);
        gut::cut(self, edge, stopped);
        for h in (0..self.humans.len()).filter(|&h| by != Some(h)) {
            let mut cut = Cut { human: h, edge, stopped, dir, force, by, on: None, clangs: stops[h].0 < 1.0, notch: stops[h].1.filter(|_| stops[h].0 <= reach), left: None };
            // one waiting already comes first, or what this one meets wouldn't be what that one left
            if self.wounds_wait() || self.cuts_waiting.iter().any(|c| c.human == h) || self.tears_waiting.iter().any(|t| t.0 == h) {
                cut.on = self.beside_cut(h, edge, stopped);
                if cut.on.is_some() {
                    self.cuts_waiting.push_back(cut);
                }
                continue;
            }
            self.cut(cut);
        }
        if !self.cars.is_empty() && force > 0.0 {
            for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let from = edge[0].lerp(edge[1], t);
                let sweep = stopped[0].lerp(stopped[1], t) - from;
                if let Some(hit) = self.world.raycast(from, sweep.normalize_or_zero(), sweep.length()) {
                    if let Some(id) = self.object_of(hit.body) {
                        car::part_contact(&mut self.cars, id, 0.0, true);
                    }
                }
            }
        }
        reach >= 1.0
    }

    /// The nearest of someone's bodies to where a blade went and where it is now, if it came near enough to touch any.
    fn beside_cut(&self, h: usize, edge: [Vec3; 2], stopped: [Vec3; 2]) -> Option<(BodyHandle, Mat4)> {
        let middle = (edge[0] + edge[1] + stopped[0] + stopped[1]) * 0.25;
        let wide = edge.into_iter().chain(stopped).map(|p| middle.distance(p)).fold(0.0, f32::max);
        let bodies = self.humans[h].flesh.pieces.iter().filter_map(|p| self.objects.get(p.object)?.body);
        let gaps = bodies.filter_map(|b| Some((self.world.body(b)?, b))).map(|(body, b)| (body.position.distance(middle) - body.reach() - wide, body.transform(), b));
        gaps.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|n| n.0 < 0.05).map(|(_, place, body)| (body, place))
    }

    /// What a blade does to one person it's been through.
    fn cut(&mut self, Cut { human: h, mut edge, mut stopped, mut dir, force, by, on, clangs, notch, left }: Cut) {
        if h >= self.humans.len() {
            return;
        }
        // where they've got to since it went through them
        if let Some((body, was)) = on {
            let Some(now) = self.world.body(body).map(|b| b.transform()) else { return };
            let moved = now * was.inverse();
            (edge, stopped, dir) = (edge.map(|p| moved.transform_point3(p)), stopped.map(|p| moved.transform_point3(p)), moved.transform_vector3(dir));
        }
        let before = self.humans[h].injuries.len();
        let pieces = left.unwrap_or(0..self.humans[h].flesh.pieces.len());
        let (marked, left) = flesh::cut(self, h, edge, stopped, dir, force, pieces);
        let middle = (stopped[0] + stopped[1]) * 0.5;
        if marked || self.humans[h].injuries.len() > before {
            self.wounds_done += 1;
            self.alarm(AlarmKind::Blow(h), by, middle);
            self.play_sound(SoundKind::BladeCut, middle, (force / 40.0).powf(0.3).clamp(0.3, 1.2));
        }
        if clangs {
            self.play_sound(SoundKind::BladeClang, middle, 0.35);
        }
        if left.is_some() {
            let on = self.beside_cut(h, edge, stopped);
            self.cuts_waiting.push_front(Cut { human: h, edge, stopped, dir, force, by, on, clangs: false, notch, left });
            return;
        }
        // the next blow there starts where this one left off
        if let Some(at) = notch {
            self.humans[h].flesh.notch(at, force);
        }
    }

    /// Tears and cuts those there wasn't time for before.
    pub(crate) fn cut_those_waiting(&mut self) {
        while !self.wounds_wait() {
            if let Some((h, segment, other)) = self.tears_waiting.pop_front() {
                carve::tear_off(self, h, segment, other);
                continue;
            }
            // one that's still being worked out holds up only whoever it's for
            let ready = (0..self.shots_waiting.len()).find(|&i| !self.shots_waiting.range(..=i).any(|w| w.0 == self.shots_waiting[i].0 && w.1.is_coming()));
            if let Some((h, left)) = ready.and_then(|i| self.shots_waiting.remove(i)) {
                left.finish(self, h);
                continue;
            }
            let Some(cut) = self.cuts_waiting.pop_front() else { break };
            self.cut(cut);
        }
    }

    /// Swaps part of a person for the pieces it has come into. They carry on its material, bleeding and
    /// anatomy, with toughness in step with their size, and draw nothing of their own: the person's `Flesh`
    /// draws them. Returns each one's object and where its origin sat in the original's local space.
    pub(crate) fn replace_with_pieces(&mut self, id: ObjectId, pieces: &[Fragment]) -> Vec<(ObjectId, Vec3)> {
        let object = self.objects.remove(id).unwrap();
        self.renderer.remove_mesh(object.mesh);
        if let Some(old) = object.body {
            for pass in &mut self.passing {
                pass.replace(old, pieces);
            }
        }
        let mass = |world: &World, f: &Fragment| world.body(f.body).map_or(0.0, |b| b.mass());
        let whole: f32 = pieces.iter().map(|f| mass(&self.world, f)).sum();
        pieces
            .iter()
            .map(|part| {
                let share = mass(&self.world, part) / whole.max(1e-9);
                let mesh = self.renderer.create_shared_mesh(hash_key(&0u8), MeshData::default);
                let piece = self.objects.insert(Object {
                    detail_origin: object.detail_origin + part.offset,
                    anatomy: object.anatomy,
                    skin: object.skin,
                    destructible: object.destructible.map(|d| Destructible { toughness: d.toughness * share.powf(2.0 / 3.0), ..d }),
                    bleeds: object.bleeds,
                    ..Object::new(mesh, Some(part.body), object.material)
                });
                self.world.set_user_data(part.body, piece.to_bits());
                (piece, part.offset)
            })
            .collect()
    }

    /// Radial blast: breaks or dents what it can, then shoves everything in range.
    /// A charge of `charge` kg of TNT (or the equivalent) going off at `center`. Every body the
    /// blast wave reaches takes the impulse it would put on the faces it can see, so the stones of a
    /// wall facing it are torn out or broken while the house behind barely feels it. Overpressure
    /// and impulse follow Hopkinson-Cranz scaling with distance over the cube root of the charge.
    pub fn explode(&mut self, center: Vec3, charge: f32) {
        let mut blast = self.begin_explosion(center, charge);
        while self.advance_explosion(&mut blast) {}
    }

    /// Runs an explosion between simulation steps, with redraws during longer damage passes.
    pub fn queue_explosion(&mut self, center: Vec3, charge: f32) {
        self.blasts.push_back((center, charge));
    }

    pub fn disturbance_near(&self, at: Vec3, radius: f32) -> bool {
        let close = |center: Vec3, reach: f32| at.distance_squared(center) <= (radius + reach) * (radius + reach);
        self.blast.as_ref().is_some_and(|blast| close(blast.center, blast.reach))
            || self.blasts.iter().any(|&(center, charge)| close(center, BLAST_REACH * charge.cbrt()))
    }

    /// See `carve::Smash::new` for `flight`.
    pub(crate) fn queue_smash(&mut self, h: usize, object: ObjectId, point: Vec3, dir: Vec3, overmatch: f32, flight: Option<(Vec3, Vec3, f32)>) {
        if let Some(smash) = carve::Smash::new(self, h, object, point, dir, overmatch, flight) {
            self.pending_smashes.push_back(smash);
        }
    }

    /// Works out what blasts and crushing blows have done, as much as there's time for in this frame, the nearest to a blast
    /// first. Whether there's more to do.
    pub(crate) fn work_on_explosions(&mut self) -> bool {
        while let Some(mut smash) = self.pending_smashes.pop_front() {
            while smash.advance(self) {
                self.wounds_done += 1;
                if self.wounds_wait() {
                    self.pending_smashes.push_front(smash);
                    return true;
                }
            }
        }
        let next = self.blast.take().or_else(|| {
            let (center, charge) = self.blasts.pop_front()?;
            self.wounds_done += 1;
            Some(self.begin_explosion(center, charge))
        });
        let Some(mut blast) = next else { return self.reach_the_woken() || !self.blasts.is_empty() };
        while self.advance_explosion(&mut blast) {
            self.wounds_done += 1;
            if self.wounds_wait() {
                self.blast = Some(blast);
                return true;
            }
        }
        self.reach_the_woken();
        !self.blasts.is_empty()
    }

    /// Gives whoever was near a blast and wasn't made yet what it did to them, now they are. The rest of it doesn't wait: on a busy PC a
    /// charge in a crowd went off seconds after it was set off. Whether there's one to see to now.
    fn reach_the_woken(&mut self) -> bool {
        let ready = self.blasts_felt.iter().position(|&(center, charge, ..)| !self.waking_near(center, center, Self::wakes(charge)));
        let Some(k) = ready else { return false };
        let (center, charge, known) = self.blasts_felt.remove(k);
        let late: Vec<BodyHandle> = self.humans.iter().filter(|human| !human.stowed).flat_map(|human| human.parts.iter()).filter_map(|&part| self.objects.get(part)?.body).filter(|body| known.binary_search(body).is_err()).collect();
        let mut loads: Vec<(BodyHandle, Blast)> = late.into_iter().filter_map(|body| Some((body, blast_on(&self.world, &self.objects, body, center, charge)?))).collect();
        if loads.is_empty() {
            return false;
        }
        loads.sort_by(|a, b| b.1.overpressure.total_cmp(&a.1.overpressure));
        let breaks_left = loads.len();
        self.blast = Some(BlastWork { known: Some(known), people: true, center, charge, reach: BLAST_REACH * charge.cbrt(), loads: loads.into_iter(), breaks_left, chips_left: 0, smash: None });
        true
    }

    /// How near a blast is to whoever it pushes hard enough to stagger, 0.5 m/s: about 0.6 m² of 75 kg at the impulse of
    /// `blast_wave`.
    fn wakes(charge: f32) -> f32 {
        (6.0 * charge.powf(2.0 / 3.0)).clamp(2.5, (BLAST_REACH * charge.cbrt()).max(2.5))
    }

    fn begin_explosion(&mut self, center: Vec3, charge: f32) -> BlastWork {
        /// In play they're spread over as many frames as they take.
        const BREAKS_PER_BLAST: usize = 60;
        let reach = BLAST_REACH * charge.cbrt();
        self.wake_near(center, Self::wakes(charge));
        let known = self.waking_near(center, center, Self::wakes(charge)).then(|| {
            let mut known: Vec<BodyHandle> = self.humans.iter().flat_map(|human| human.parts.iter()).filter_map(|&part| self.objects.get(part)?.body).collect();
            known.sort_unstable();
            known
        });
        if let Some(known) = &known {
            self.blasts_felt.push((center, charge, known.clone()));
        }
        racks::blast(self, center, charge);
        self.flash(center, Vec3::new(1.0, 0.6, 0.25), 400.0, reach * 0.6, 0.25);
        let ground = self.world.raycast(center + Vec3::Y * 0.5, Vec3::NEG_Y, reach);
        if let Some(hit) = &ground {
            self.gore.scorch(hit.point + hit.normal * 0.01, hit.normal, charge.cbrt() * 1.5);
        }
        self.gore.fireball(center, ground.map(|hit| hit.point), charge);
        self.play_sound(SoundKind::Explosion { kg_tnt: charge }, center, (1.2 * charge.cbrt()).clamp(1.0, 4.0));
        self.alarm(AlarmKind::Bang, None, center);
        let ext = Vec3::splat(reach);

        // the worst-hit first, which is what's nearest and not what's biggest, and only so many broken in one go
        let mut cands = Vec::new();
        self.world.query_aabb(center - ext, center + ext, |h| cands.push(h));
        cands.sort_unstable();
        cands.dedup();
        let (world, objects) = (&self.world, &self.objects);
        let mut loads: Vec<(BodyHandle, Blast)> = cands.into_par_iter().with_min_len(16).filter_map(|h| Some((h, blast_on(world, objects, h, center, charge)?))).collect();
        loads.sort_by(|a, b| b.1.overpressure.total_cmp(&a.1.overpressure));
        BlastWork { known, people: false, center, charge, reach, loads: loads.into_iter(), breaks_left: BREAKS_PER_BLAST, chips_left: CHIPS_PER_STEP * 2, smash: None }
    }

    fn advance_explosion(&mut self, work: &mut BlastWork) -> bool {
        // the push is over in a couple of milliseconds this close in
        const BLAST_LASTS: f32 = 0.002;
        /// Reflected overpressure that takes a limb apart, kPa: about what 100 g of TNT does a hand's breadth away. A
        /// guess, set so limbs come off within about a meter of half a kilo, where they're found to.
        const BURSTS_FLESH: f32 = 15_000.0;
        if let Some(smash) = &mut work.smash {
            if smash.advance(self) {
                return true;
            }
            work.smash = None;
        }
        if let Some((body, blast)) = work.loads.next() {
            let Some(id) = self.object_of(body) else { return true };
            let human = self.human_of(id);
            if let Some(human) = human {
                self.blast_injury(human, blast.overpressure);
                // this near, what the wave does to a limb has little to do with how far it throws it: it's crushed
                // and stripped where it's worst, and past that the bone breaks
                let worst = blast.overpressure / BURSTS_FLESH;
                if worst > 0.4 && work.breaks_left > 0 {
                    work.breaks_left -= 1;
                    if worst > 1.0 {
                        work.smash = carve::Smash::new(self, human, id, blast.at, blast.dir, worst, None);
                    } else {
                        flesh::fracture(self, human, id, blast.at, blast.dir, worst * 8.0);
                    }
                } else if self.objects.get(id).and_then(|o| o.destructible).is_some_and(|d| blast.impulse >= d.toughness) {
                    tear::blown(self, human, blast.impulse / BLAST_LASTS);
                }
                return true;
            }
            let Some(d) = self.objects.get(id).and_then(|o| o.destructible) else { return true };
            if blast.impulse >= d.toughness {
                if work.breaks_left > 0 {
                    work.breaks_left -= 1;
                    self.damage(id, blast.at, blast.dir, blast.impulse);
                    if let Some(human) = self.human_of(id).or(human) {
                        tear::blown(self, human, blast.impulse / BLAST_LASTS);
                    }
                }
            } else if work.chips_left > 0 && d.chips_at(false).is_some_and(|t| blast.impulse >= t) {
                work.chips_left -= 1;
                self.chip(id, blast.at, blast.dir, blast.impulse);
            }
            return true;
        }

        let BlastWork { center, charge, reach, .. } = *work;
        let ext = Vec3::splat(reach);
        if !work.people {
            self.rubble.blast(center, reach, |d| blast_wave(d, charge).map(|b| b.1));
        }
        // then everything still there, broken pieces included, takes its push. A push too small to
        // shift a stone against the mortar holding it, under about 0.3 m/s, would only wake it and
        // the wall round it for nothing, and that's what made whole houses shake
        // The pieces broken off by now are in none of the world's trees yet, and every ray would be tried on each of
        // them: the few hundred a rocket breaks off took 25 ms of the rays below
        self.world.refresh_rays();
        let mut cands = Vec::new();
        self.world.query_aabb(center - ext, center + ext, |h| cands.push(h));
        cands.sort_unstable();
        cands.dedup();
        // whoever's still being made has theirs when they are
        let known = work.known.as_ref();
        let whose = |body: &BodyHandle| {
            let late = known.is_some_and(|known| known.binary_search(body).is_err()) && object_on(&self.world, &self.objects, *body).is_some_and(|o| o.bleeds);
            late == work.people
        };
        // A stone of a house on its footing is pushed out of its place only by more than its mortar and what stands on
        // it hold it with, and the world works that out (see `World::apply_impulses`). Pushing one changes nothing the
        // next one's push is worked out from, so they're all worked out first and then given together
        cands.retain(|body| self.world.body(*body).is_some_and(|b| b.is_dynamic()) && whose(body));
        let (world, objects) = (&self.world, &self.objects);
        // a ray each, and in a shop that's thousands of them
        let pushes: Vec<(BodyHandle, Vec3, Vec3)> = through(&cands, 128, |&body| {
            let blast = blast_on(world, objects, body, center, charge)?;
            let pushed = world.body(body).is_some_and(|b| blast.impulse > b.mass() * 0.3);
            pushed.then_some((body, blast.dir * blast.impulse, blast.at))
        });
        self.world.apply_impulses(pushes);
        false
    }

    /// The blast wave itself on a person: past about 200 kPa it tears the lungs (Bowen's curves put
    /// the threshold of lung injury there and half dying near 700 kPa for a few milliseconds).
    fn blast_injury(&mut self, human: usize, overpressure: f32) {
        let time = self.time;
        let h = &mut self.humans[human];
        if overpressure > 200.0 {
            for lung in ["left lung", "right lung"] {
                h.injure(h.structure_named(lung), Harm::Blasted, time);
            }
        }
        if overpressure > 700.0 {
            h.injure(h.structure_named("cerebrum"), Harm::Blasted, time);
            h.vitals.stop_heart("blast wave through the chest");
        }
    }

    /// The noise of something coming to pieces, and what it throws up. A pane's size, or a lump's mass, sets how loud.
    fn hear_break(&mut self, object: &Object, destructible: Destructible, fragments: &[Fragment], point: Vec3, kick: Vec3) {
        if object.bleeds {
            return;
        }
        let bodies = || fragments.iter().filter_map(|f| self.world.body(f.body));
        if destructible.is_glass() {
            let (low, high) = bodies().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(low, high), b| (low.min(b.position), high.max(b.position)));
            let size = if low.x <= high.x { (high - low).max_element() } else { 0.0 };
            self.play_sound(SoundKind::GlassBreak { pane_size: size }, point, (0.4 + 0.3 * size).clamp(0.4, 1.3));
            return;
        }
        let mass: f32 = bodies().map(|b| b.mass()).sum();
        // 5 kg of masonry going is a firm crash; a wall's worth is clamped
        self.play_sound(SoundKind::MasonryBreak { mass }, point, (mass / 5.0).powf(0.25).clamp(0.3, 1.5));
        if destructible.grain == Grain::Long {
            self.gore.splinters(point, kick.normalize_or(Vec3::Y), destructible.inner.color, (mass / 3.0).clamp(0.3, 3.0));
        }
    }

    /// What two bodies knocking together sound like, by what they're made of.
    fn knock_sound(&self, a: BodyHandle, b: BodyHandle) -> SoundKind {
        let surface = |body| self.object_of(body).and_then(|id| self.objects.get(id)).map(|o| o.material.surface);
        let (a, b) = (surface(a), surface(b));
        let any = |kinds: &[Surface]| [a, b].iter().flatten().any(|s| kinds.contains(s));
        if any(&[Surface::Flesh, Surface::Skin, Surface::Bone]) {
            SoundKind::FleshHit
        } else {
            SoundKind::Impact { hard: any(&[Surface::Stone, Surface::Slate, Surface::Metal, Surface::Glass, Surface::Broken, Surface::Brick, Surface::Paint, Surface::Asphalt]) }
        }
    }

    /// Breaking bones are heard when they happen, wherever they were broken from.
    fn hear_injuries(&mut self) {
        self.injuries_heard.resize(self.humans.len(), 0);
        for h in 0..self.humans.len() {
            let heard = self.injuries_heard[h];
            let injuries = &self.humans[h].injuries;
            let loud = injuries[heard.min(injuries.len())..].iter().filter(|i| matches!(i.harm, Harm::Broken | Harm::Dislocated | Harm::Crushed | Harm::TornApart)).count();
            self.injuries_heard[h] = injuries.len();
            if loud == 0 {
                continue;
            }
            let at = self.humans[h].parts.iter().find_map(|&p| self.objects.get(p)?.body.and_then(|b| self.world.body(b))).map(|b| b.position);
            if let Some(at) = at {
                self.play_sound(SoundKind::BoneSnap, at, (0.5 + 0.2 * loud as f32).min(1.2));
            }
        }
    }

    /// Applies an impact of `impact` N·s at `point`, pushing along `dir`, to a destructible object.
    /// What happens depends on the material: crumbling, shattering or denting.
    pub fn damage(&mut self, id: ObjectId, point: Vec3, dir: Vec3, impact: f32) -> bool {
        self.damage_area(id, point, dir, impact, 0.0)
    }

    /// Like `damage`, for a load spread over roughly `spread` meters around `point` (wider dents).
    pub fn damage_area(&mut self, id: ObjectId, point: Vec3, dir: Vec3, impact: f32, spread: f32) -> bool {
        if let Some(h) = self.human_of(id) {
            let toughness = self.objects.get(id).and_then(|o| o.destructible).map_or(f32::MAX, |d| d.toughness);
            if impact > 2.0 {
                self.bruise_human(id, point, impact);
            }
            if impact >= toughness * flesh::SMASH {
                self.queue_smash(h, id, point, dir, impact / (toughness * flesh::SMASH), None);
            } else if impact >= toughness {
                flesh::break_in_turn(self, h, id, point, dir, impact / toughness, None);
            }
            return impact >= toughness;
        }
        let Some(object) = self.objects.get(id) else { return false };
        if object.built.is_some() {
            return self.hit_built_over(id, point, dir, impact, spread);
        }
        if let Some(rack) = object.rack {
            return racks::struck(self, rack as usize, point, dir, impact, spread);
        }
        let (Some(body), Some(destructible)) = (object.body, object.destructible) else { return false };
        let toughness = destructible.toughness + object.hardened;
        if impact < toughness {
            return false;
        }
        match destructible.failure {
            Failure::Crumble { pieces } => {
                if impact >= toughness * BURST && self.crumbles_away(id, dir, impact) {
                    return true;
                }
                let Some(whole) = self.world.body(body).cloned() else { return false };
                let Shape::Hull(hull) = &whole.shape else { return false };
                // bits fly off at a fair share of the speed the blow would give the whole of it
                let kick = dir * (impact / whole.mass() * 0.4).min(12.0);
                let (grain, volume) = (destructible.grain.weights(hull), hull.volume());
                let seed = self.next_seed();
                let overmatch = impact / toughness;
                if overmatch < BURST {
                    // Estimate: a moderate blow removes about one percent of a unit per toughness multiple.
                    let spall = (volume * 0.01 * overmatch).min(2e-4);
                    self.spall(&whole, destructible, point, -dir, spall);
                    return self.chip(id, point, dir, impact);
                }
                // what it was mortared or welded to, and where
                let neighbors: Vec<(BodyHandle, Vec3)> = self
                    .world
                    .body_joints(body)
                    .iter()
                    .filter_map(|&jh| {
                        let j = self.world.joint(jh)?;
                        match (j.a == body, j.b == body) {
                            (true, _) => Some((j.b, self.world.body(body)?.to_world(j.local_a))),
                            (_, true) => Some((j.a, self.world.body(body)?.to_world(j.local_b))),
                            _ => None,
                        }
                    })
                    .collect();
                // bursting, stone and brick go every way at once into lumps, whatever way they'd rather split
                let grain = if destructible.grain == Grain::Long { grain } else { grain.lerp(Vec3::ONE, 0.8) };
                let fragments = self.world.fracture(body, point, pieces, grain, seed);
                if fragments.is_empty() {
                    return false;
                }
                if destructible.strength > 0.0 {
                    self.gore.dust(point, -dir, destructible.inner.color, (volume * 400.0).min(3.0));
                }
                self.replace_with_fragments(id, destructible, &fragments, Break { kick, ..Break::at(point) });
                self.crack_neighbors(&neighbors, dir, impact);
                true
            }
            Failure::Shatter | Failure::Dice { .. } | Failure::Laminate { .. } => self.hit_glass(id, point, dir, impact, None, 0.0),
            Failure::Dent { stiffness, max_depth } => {
                let depth = ((impact - toughness) / stiffness).min(max_depth);
                self.objects.get_mut(id).unwrap().hardened += depth * stiffness * 0.5;
                self.dent(id, point, dir, depth, spread);
                true
            }
        }
    }

    /// A blunt hit on glass. Glass strength comes down to tiny surface flaws that differ from pane
    /// to pane, so whether it breaks is a chance rather than a threshold: Weibull statistics, with a
    /// modulus of about 7 for float glass. A hit at the rated toughness breaks it 63% of the time.
    fn hit_glass(&mut self, id: ObjectId, point: Vec3, dir: Vec3, impact: f32, speed: Option<f32>, caliber: f32) -> bool {
        let Some(destructible) = self.objects.get(id).and_then(|o| o.destructible) else { return false };
        let chance = 1.0 - (-(impact / destructible.toughness).powi(7)).exp();
        Rng::new(self.next_seed()).f32() < chance && self.break_glass(id, point, dir, impact, speed, caliber)
    }

    /// A windscreen takes what it costs to tear and no more, but the solver has already stopped what hit
    /// it, so that gets the rest back, off the car the pane was in (`car`, a collision group, or zero).
    /// Only the closing speed counts, so it's the same whichever of the two was moving.
    fn through_laminate(&mut self, hit: Hit, car: u32) {
        let Some((by, impulse)) = hit.by else { return };
        if !self.world.body(by).is_some_and(Body::is_dynamic) {
            return;
        }
        // the blow is the two's shared mass times their closing speed, so half of it times the speed is
        // the energy between them
        let energy = 0.5 * hit.impact * hit.speed;
        let left = (1.0 - TEARS_LAMINATE / energy.max(1.0)).max(0.0).sqrt();
        let back = impulse - hit.impact * (1.0 - left);
        if back <= 0.0 {
            return;
        }
        let at = self.world.body(by).unwrap().position;
        self.world.apply_impulse(by, hit.dir * back, at);
        if car == 0 {
            return;
        }
        // shared out evenly, or it would tear loose whatever it was put on
        let of_car: Vec<BodyHandle> = self.world.bodies().filter(|(h, b)| *h != by && b.is_dynamic() && b.collision_group == car).map(|(h, _)| h).collect();
        let mass: f32 = of_car.iter().filter_map(|&h| self.world.body(h)).map(Body::mass).sum();
        for h in of_car {
            if let Some(body) = self.world.body_mut(h) {
                body.linear_velocity -= hit.dir * (back / mass);
            }
        }
    }

    /// Breaks a pane of glass hit at `point` by something pushing `momentum` (N·s) into it.
    ///
    /// Radial cracks run as far as the plate bends. That grows with the momentum it takes and
    /// shrinks with thickness, since glass strength goes with thickness squared. It's scaled so a
    /// rifle round, which barely slows going through, leaves radial cracks around 20 cm long,
    /// while a thrown brick takes out the whole window. When the projectile's `speed` is known,
    /// faster hits send out more radial cracks: they double for every 4x in speed (Vandenberghe
    /// et al. 2013, filmed at 30,000 fps). A bullet of `caliber` meters also crushes a hole to dust.
    pub(crate) fn break_glass(&mut self, id: ObjectId, point: Vec3, dir: Vec3, momentum: f32, speed: Option<f32>, caliber: f32) -> bool {
        if self.crumbles_away(id, dir, momentum) {
            return true;
        }
        let seed = self.next_seed();
        let Some(object) = self.objects.get(id) else { return false };
        let (Some(handle), Some(destructible)) = (object.body, object.destructible) else { return false };
        let Some(body) = self.world.body(handle) else { return false };
        let Shape::Hull(hull) = &body.shape else { return false };
        let size = hull.max - hull.min;
        let crazed = object.crack.is_some() || size.max_element() < CLUMP;
        let local_impact = body.to_local(point);
        // the exit side spalls off in a Hertzian cone about 22° off the surface, so the hole
        // through the pane is much wider than the bullet
        let hole = if caliber > 0.0 { caliber * 0.5 + size.min_element() / 22f32.to_radians().tan() } else { 0.0 };

        // a tempered cube is bigger than the hole, so at least the one the bullet went through goes
        let dust_radius = match destructible.failure {
            Failure::Dice { .. } if hole > 0.0 => hole.max(CLUMP * 0.6),
            _ => hole,
        };

        let (fragments, joins) = match destructible.failure {
            Failure::Shatter => {
                let spokes = match speed {
                    Some(v) => (6.0 * (v / 15.0).sqrt()).clamp(3.0, 24.0),
                    None => (6.0 + (momentum / destructible.toughness).sqrt() * 2.0).min(18.0),
                } as usize;
                let first_ring = if hole > 0.0 { hole } else { size.length() * 0.055 };
                let reach = 0.5 * (0.006 / size.min_element()) * momentum.sqrt();
                self.world.shatter(handle, point, spokes, first_ring, reach, seed)
            }
            // tempered glass is stressed all through, so once it goes it all goes, however it was hit,
            // but the dice hang together in clumps that subdivide before crumbling
            Failure::Dice { cell } if crazed && size.max_element() <= 0.055 => {
                let Some(clump) = self.world.remove_body(handle) else { return false };
                let object = self.objects.remove(id).unwrap();
                self.renderer.remove_mesh(object.mesh);
                self.rubble.crumble(&mut self.renderer, &clump, grain_stuff(destructible), GrainShape::Dice, cell, dir * (momentum / clump.mass()).min(4.0) * 0.3);
                return true;
            }
            Failure::Dice { .. } if crazed => (self.world.dice(handle, (size.max_element() * 0.42).max(0.03), seed), Vec::new()),
            Failure::Dice { .. } => (self.world.dice(handle, CLUMP, seed), Vec::new()),
            Failure::Laminate { .. } => {
                if momentum < destructible.tears_at() || size.max_element() < FLAP {
                    let first_ring = if hole > 0.0 { hole } else { size.length() * 0.04 };
                    let cracks = crack_mesh(hull, local_impact, first_ring, 0.35 * momentum.sqrt(), seed, destructible.inner);
                    let body = body.clone();
                    self.crack_laminate(id, &body, cracks, destructible, point, dir);
                    return true;
                }
                (self.world.dice(handle, FLAP, seed), Vec::new())
            }
            _ => return false,
        };
        if fragments.is_empty() {
            return false;
        }

        let mut crushed = false;
        for f in &fragments {
            if f.offset.distance(local_impact) < dust_radius {
                let gone = self.world.remove_body(f.body);
                if let (Some(gone), Failure::Dice { cell }) = (gone, destructible.failure) {
                    self.rubble.crumble(&mut self.renderer, &gone, grain_stuff(destructible), GrainShape::Dice, cell, dir * 3.0);
                }
                crushed = true;
            }
        }
        if crushed {
            let count = ((dust_radius / 0.002).powi(2) as usize).min(200);
            let dust_mass = 2500.0 * std::f32::consts::PI * dust_radius * dust_radius * size.min_element();
            self.gore.glass_dust(point, dir, momentum * 0.5 / dust_mass, count);
        }
        let crack = Some((point, self.time));
        self.replace_with_fragments(id, destructible, &fragments, Break { kick: Vec3::ZERO, crack, joins: &joins, point });

        // what the bullet loses going through goes into the glass: half into the dust above, half
        // flicking out the shards round the hole, the nearest hardest
        if dust_radius > 0.0 {
            let near: Vec<(BodyHandle, f32)> = fragments
                .iter()
                .filter(|f| self.world.body(f.body).is_some())
                .map(|f| (f.body, f.offset.distance(local_impact).max(dust_radius)))
                .filter(|&(_, d)| d < dust_radius * 4.0)
                .collect();
            let total: f32 = near.iter().map(|&(_, d)| 1.0 / d).sum();
            for (body, d) in near {
                let at = self.world.body(body).unwrap().position;
                self.world.apply_impulse(body, dir * momentum * 0.5 * (1.0 / d) / total, at);
            }
        }
        true
    }

    /// Adds cracks to a laminated pane, which stays in one piece: they show, and slivers flake off the
    /// face that was hit and more off the far one.
    fn crack_laminate(&mut self, id: ObjectId, body: &Body, cracks: MeshData, destructible: Destructible, point: Vec3, dir: Vec3) {
        let now = self.time;
        let Some(object) = self.objects.get_mut(id) else { return };
        let Shape::Hull(hull) = &body.shape else { return };
        let material = object.material;
        let pane = object.cracked.get_or_insert_with(|| Box::new(hull_mesh(hull, material, destructible.inner)));
        pane.append(&cracks);
        object.crack.get_or_insert((point, now));
        self.renderer.update_mesh(object.mesh, pane);
        self.spall(body, destructible, point, -dir, 4e-7);
        self.spall(body, destructible, point, dir, 1e-6);
    }

    /// Chips and cracks an object hit too softly to crumble it. It splits into pieces that stay
    /// welded together and to whatever it was mortared to, with a loose chip knocked out where it
    /// was hit. Harder hits make a bigger chip and more cracks, and every piece can be chipped
    /// and cracked again in turn.
    pub fn chip(&mut self, id: ObjectId, point: Vec3, dir: Vec3, impact: f32) -> bool {
        let Some(object) = self.objects.get(id) else { return false };
        if object.built.is_some() {
            return self.hit_built(id, point, dir, impact);
        }
        let (Some(handle), Some(destructible)) = (object.body, object.destructible) else { return false };
        let Some(body) = self.world.body(handle) else { return false };
        let Shape::Hull(hull) = &body.shape else { return false };
        // too small a piece just stays as it is until something breaks it outright
        if destructible.strength <= 0.0 || hull.volume() < destructible.min_volume * 4.0 {
            return false;
        }
        let severity = (impact / destructible.toughness).min(1.0);
        // a light knock only flakes bits off the face. Cracking every stone that's jarred would leave
        // thousands of bodies that still look like whole stones
        if severity < CRACKS_AT || self.crowded && object.debris {
            let body = body.clone();
            self.spall(&body, destructible, point, -dir, 1e-5 + 6e-5 * severity);
            self.gore.dust(point, -dir, destructible.inner.color, 0.1 + severity * 0.4);
            return true;
        }
        let chip = (0.015 + 0.05 * severity).min((hull.max - hull.min).min_element() * 0.4);
        let cracking = Cracking {
            pieces: 2 + ((severity - CRACKS_AT) * 8.0) as usize,
            chip,
            strength: destructible.strength,
            grain: destructible.grain.weights(hull),
        };
        let seed = self.next_seed();
        let pieces = self.world.split(handle, point, cracking, seed);
        if pieces.is_empty() {
            return false;
        }
        let fragments: Vec<Fragment> = pieces.iter().map(|(f, _)| *f).collect();
        self.gore.dust(point, -dir, destructible.inner.color, 0.2 + severity * 0.5);
        self.replace_with_fragments(id, destructible, &fragments, Break::at(point));
        // the chip spalls off back the way the blow came
        for (fragment, is_chip) in pieces {
            if let Some(b) = self.world.body(fragment.body).filter(|_| is_chip) {
                let (at, kick) = (b.position, -dir * b.mass() * (1.0 + 3.0 * severity));
                self.world.apply_impulse(fragment.body, kick, at);
            }
        }
        true
    }

    /// Crushes `volume` m³ of `body` round `point` to rubble, flying off along `out`.
    pub(crate) fn spall(&mut self, body: &Body, destructible: Destructible, point: Vec3, out: Vec3, volume: f32) {
        if let Some(shape) = destructible.grains() {
            self.rubble.spall(&mut self.renderer, body, point, volume.cbrt() * 1.5, volume, grain_stuff(destructible), shape, out * 2.0);
        }
    }

    /// A crumbling brick or stone jars what it was mortared to: each neighbor takes a share of the
    /// blow where they joined, and cracks or chips if that's enough.
    fn crack_neighbors(&mut self, neighbors: &[(BodyHandle, Vec3)], dir: Vec3, impact: f32) {
        let blow = impact * 0.25;
        for &(body, at) in neighbors.iter().take(4) {
            let Some(id) = self.object_of(body) else { continue };
            let Some(d) = self.objects.get(id).and_then(|o| o.destructible) else { continue };
            if d.chips_at(false).is_some_and(|t| blow >= t) {
                self.chip(id, at, dir, blow.min(d.toughness * 0.99));
            }
        }
    }

    /// Swaps a broken object for its fragments, each a new object that carries on its material,
    /// tissue and bleeding. `joins` are pairs of fragments still joined by whole material, and
    /// fragments whose body has already been removed are skipped.
    pub(crate) fn replace_with_fragments(
        &mut self,
        id: ObjectId,
        destructible: Destructible,
        fragments: &[Fragment],
        Break { point, kick, crack, joins }: Break,
    ) {
        let piece_seed = self.next_seed();
        let object = self.objects.remove(id).unwrap();
        self.renderer.remove_mesh(object.mesh);
        if object.bleeds {
            self.gore.burst(point, 1.0);
        }
        let volume_of = |world: &World, f: &Fragment| match world.body(f.body).map(|b| &b.shape) {
            Some(Shape::Hull(hull)) => hull.volume(),
            _ => 0.0,
        };
        let whole: f32 = fragments.iter().map(|f| volume_of(&self.world, f)).sum();
        self.hear_break(&object, destructible, fragments, point, kick);

        let look = BrokenLook { destructible, material: object.material, mortar: object.mortar, bleeds: object.bleeds, detail_origin: object.detail_origin, seed: piece_seed, seen: object.seen.clone() };
        // in play they're only cut to shape at first, and what's rough about them follows in a frame or three
        let rough_later = self.can_wait() && look.is_slow();
        let looks = |i: usize, hull: &Hull, hidden: &[usize]| if rough_later { (None, look.plain(i, hull, hidden, fragments[i].offset)) } else { look.mesh(i, hull, hidden, fragments[i].offset) };
        let mut rough = Vec::new();
        // Making the pieces' meshes was most of what breaking a stone or a pane cost, a millisecond or so a piece, so
        // they're made on every core first, as the pieces are joined before any is dealt with below. Dealing with one
        // can bare a face of another (one turned to grit takes its joints with it), and a piece whose hidden faces come
        // out different by its turn is made again there. Dust and grit get no mesh.
        let mut ahead: Vec<_> = fragments
            .par_iter()
            .enumerate()
            .map(|(i, fragment)| {
                let body = self.world.body(fragment.body)?;
                let Shape::Hull(hull) = &body.shape else { return None };
                let dust = if destructible.is_glass() {
                    hull.volume() < SHARD_VOLUME
                } else {
                    // joints only go while the pieces are dealt with, so one that has none now has none by its turn
                    destructible.grains().is_some() && ((body.mass() < RUBBLE_MASS && !self.world.has_joints(fragment.body)) || body.mass() < SLIVER_MASS)
                };
                if dust {
                    return None;
                }
                let hidden = faces_against_joined(&self.world, fragments, joins, i);
                let made = looks(i, hull, &hidden);
                Some((hidden, made))
            })
            .collect();

        for (i, fragment) in fragments.iter().enumerate() {
            let Some((volume, mass, pos, hull)) = self.world.body(fragment.body).and_then(|b| match &b.shape {
                Shape::Hull(hull) => Some((hull.volume(), b.mass(), b.position, Arc::clone(hull))),
                _ => None,
            }) else { continue };
            if destructible.is_glass() {
                if volume < SHARD_VOLUME {
                    self.gore.glass_dust(pos, kick.normalize_or(Vec3::Y), kick.length().max(1.0), 2);
                    self.world.remove_body(fragment.body);
                    continue;
                }
                // Drop joints on tiny slivers rather than turning them into opaque rubble or destabilizing frame welds.
                if mass < SLIVER_MASS && self.world.has_joints(fragment.body) {
                    for j in self.world.body_joints(fragment.body).to_vec() {
                        self.world.remove_joint(j);
                    }
                }
            } else {
                let small = mass < RUBBLE_MASS;
                if let Some(shape) = destructible.grains().filter(|_| (small && !self.world.has_joints(fragment.body)) || mass < SLIVER_MASS) {
                    let body = self.world.body(fragment.body).unwrap();
                    self.rubble.crumble(&mut self.renderer, body, grain_stuff(destructible), shape, volume.cbrt(), kick);
                    self.world.remove_body(fragment.body);
                    continue;
                }
            }
            let hidden = faces_against_joined(&self.world, fragments, joins, i);
            let (shared, made) = match ahead[i].take() {
                Some((then, made)) if then == hidden => made,
                _ => looks(i, &hull, &hidden),
            };
            let mesh = match shared {
                Some(key) => self.renderer.create_shared_mesh(key, || made),
                None => self.renderer.create_mesh(&made),
            };
            let keeps_breaking = volume > destructible.min_volume * 1.5;
            let piece = self.objects.insert(Object {
                detail_origin: object.detail_origin + fragment.offset,
                crack,
                mortar: object.mortar,
                substance: object.substance,
                anatomy: object.anatomy,
                skin: object.skin,
                destructible: keeps_breaking.then_some(match destructible.failure {
                    // a smaller piece breaks more easily, in step with its cross-section
                    Failure::Crumble { pieces } => Destructible {
                        failure: Failure::Crumble { pieces: (pieces / 2).max(3) },
                        toughness: destructible.toughness * (volume / whole).powf(2.0 / 3.0),
                        ..destructible
                    },
                    // a shard breaks by its size (see `shard_toughness`), a clump of dice at a meter and a half a second
                    Failure::Shatter => Destructible { toughness: destructible.toughness.min(shard_toughness(mass, &hull).max(0.0018)), ..destructible },
                    Failure::Dice { .. } => Destructible { toughness: destructible.toughness.min(mass * 1.5), ..destructible },
                    Failure::Dent { .. } | Failure::Laminate { .. } => destructible,
                }),
                bleeds: object.bleeds,
                seen: object.seen.as_ref().map(|(seen, from)| (seen.clone(), *from + fragment.offset)),
                debris: !object.bleeds,
                ..Object::new(mesh, Some(fragment.body), object.material)
            });
            self.world.set_user_data(fragment.body, piece.to_bits());
            if rough_later {
                rough.push((piece, i, hull, hidden, fragment.offset));
            }
            if object.bleeds && volume > 0.001 {
                self.gore.attach_bleeder(fragment.body, Vec3::ZERO, Vec3::Y, 3.0);
            }
            if !object.bleeds && mass < 0.45 {
                self.grit_pending.push(piece);
                // sheets of glass lie on each other as they'd lie on the floor, and of the rest it's only the smallest
                if destructible.is_glass() || mass < 0.2 {
                    self.world.make_litter(fragment.body);
                }
            }
        }
        if !rough.is_empty() {
            self.roughening.push(soon(move || rough.into_par_iter().map(|(piece, i, hull, hidden, offset)| (piece, look.mesh(i, &hull, &hidden, offset).1)).collect()));
        }
    }

    /// Everyone's loose clothes in play. How they swing is worked out beside the game, from how things stood when it was begun, and
    /// put on when it's done, mostly by the next frame; until then what's drawn of them goes on with the bones it hangs from.
    /// `hung` is each person's bones, the groups of pieces of theirs that are joined and how far off they are; `remade`, whether
    /// they've just been opened; and `swings`, for those near enough to see it, whether they're out of the picture.
    fn swing(&mut self, hung: &[(Vec<Mat4>, Vec<usize>, f32)], remade: &[bool], swings: &[Option<bool>], dt: f32) {
        self.swung_for += dt;
        let mut done: HashMap<ObjectId, Swung> = HashMap::default();
        match self.swinging.take().map(Later::take) {
            Some(Ok(swung)) => done.extend(swung.into_iter().map(|s| (s.object, s))),
            Some(Err(later)) => self.swinging = Some(later),
            None => {}
        }
        let begins = self.swinging.is_none() && self.swung_for > 0.0;
        let mut next = Vec::new();
        for (i, (human, (bones, group, _))) in self.humans.iter_mut().zip(hung).enumerate().filter(|(_, (_, h))| !h.0.is_empty()) {
            for w in &mut human.flesh.clothes {
                let Some(object) = w.object else { continue };
                let Some(drawn) = self.objects.get(object).map(|o| o.mesh) else { continue };
                if let Some(swung) = done.remove(&object).filter(|swung| swung.changes == w.changes && swings[i].is_some()) {
                    self.renderer.update_mesh(drawn, &swung.mesh);
                    w.go_on_from(swung.hangs);
                }
                // far off, or not seen before, it's drawn as it was cut
                let still = if swings[i].is_none() { remade[i] || !w.still || w.stained && !human.stood_for } else { w.is_new() };
                if still {
                    let mesh = w.hang_still(group);
                    self.renderer.update_mesh(drawn, &mesh);
                }
                if let Some(behind) = swings[i].filter(|_| begins) {
                    if remade[i] || w.still || !(behind || w.rests(bones)) {
                        next.push((object, w.changes, w.as_it_is(), bones.clone(), group.clone(), human.flesh.scale));
                    }
                }
                self.renderer.set_bones(drawn, if w.still { bones.clone() } else { w.carried(bones) });
            }
        }
        if next.is_empty() {
            return;
        }
        let (gravity, dt) = (self.world.gravity, std::mem::take(&mut self.swung_for));
        self.swinging = Some(by_next_frame(move || {
            next.into_par_iter()
                .map(|(object, changes, garment, bones, group, scale)| {
                    let (mesh, hangs) = garment.swung(&bones, &group, scale, gravity, dt);
                    Swung { object, changes, mesh, hangs }
                })
                .collect()
        }));
    }

    /// Puts what's rough about broken pieces on those it's been worked out for since the last frame.
    fn roughen(&mut self) {
        const TIME: Duration = Duration::from_millis(2);
        let started = Instant::now();
        for made in std::mem::take(&mut self.roughening) {
            match made.take() {
                Ok(pieces) => self.roughened.extend(pieces),
                Err(made) => self.roughening.push(made),
            }
        }
        while let Some((piece, mesh)) = self.roughened.pop_front() {
            if let Some(object) = self.objects.get(piece) {
                self.renderer.remake_mesh(object.mesh, &mesh);
            }
            if self.can_wait() && started.elapsed() > TIME {
                break;
            }
        }
    }

    /// Cuts a breakable object in two along the plane through `point`, however tough it is, and returns
    /// the pieces. Nothing if it isn't a breakable solid or the plane misses it.
    pub(crate) fn slice_object(&mut self, id: ObjectId, point: Vec3, normal: Vec3) -> Option<Vec<ObjectId>> {
        self.slice_with(id, point, normal, false)
    }

    /// `slice_object` for a piece a cut has just made, however small: one too small to break any more (see
    /// `keeps_breaking`) can still be cut a second time in the same blow. Only for the pieces of the blow in hand:
    /// cutting every chip lying about would turn the world to dust.
    pub(crate) fn slice_chip(&mut self, id: ObjectId, point: Vec3, normal: Vec3) -> Option<Vec<ObjectId>> {
        self.slice_with(id, point, normal, true)
    }

    fn slice_with(&mut self, id: ObjectId, point: Vec3, normal: Vec3, chips: bool) -> Option<Vec<ObjectId>> {
        // a building isn't cut with a blade, but sheet metal that's come out of its picture tears
        let object = self.objects.get(id).filter(|o| o.built.is_none() || o.dent.is_some())?;
        let built = object.built.clone();
        let destructible = match object.destructible {
            Some(destructible) => destructible,
            None if chips => Destructible {
                inner: object.material.broken(),
                toughness: f32::MAX,
                failure: Failure::Crumble { pieces: 3 },
                min_volume: f32::MAX,
                strength: 0.0,
                grain: Grain::None,
            },
            None => return None,
        };
        let body = object.body?;
        let original = self.world.body(body)?.clone();
        let halves = self.world.slice(body, point, normal)?;
        let fragments: Vec<Fragment> = halves
            .into_iter()
            .filter_map(|body| Some(Fragment { body, offset: original.to_local(self.world.body(body)?.position) }))
            .collect();
        self.replace_with_fragments(id, destructible, &fragments, Break::at(point));
        let pieces: Vec<ObjectId> = fragments.iter().filter_map(|f| self.object_of(f.body)).collect();
        if let Some(built) = built {
            self.torn_from_built(*built, &pieces);
        }
        Some(pieces)
    }

    /// Pushes the surface of a dentable object in along `dir` around `point`. The dent is at least
    /// `spread` wide, and wider the deeper it goes. In play it may be a frame or a few before it's there.
    pub fn dent(&mut self, id: ObjectId, point: Vec3, dir: Vec3, depth: f32, spread: f32) {
        let seed = self.next_seed() as u32;
        let Some(object) = self.objects.get(id).filter(|object| object.dent.is_some()) else { return };
        let Some(body) = object.body.and_then(|body| self.world.body(body)) else { return };
        let radius = (0.1 + depth * 2.4).max(spread + 0.1).min(1.5);
        self.dents_waiting.push(Dent { id, point: body.to_local(point), dir: body.rotation.inverse() * dir.normalize_or_zero(), depth, radius, seed });
        if !self.can_wait() {
            self.make_dents();
        }
    }

    /// Makes the dents there's time for in this frame, the oldest first. Each sheet's are made together, since its hull, its
    /// normals and what the card has of it are worked out over the whole of it however small the dent: a blast's hundred
    /// dents in forty shelves took a quarter of a second of one frame made one after another.
    fn make_dents(&mut self) {
        const TIME: Duration = Duration::from_millis(2);
        /// Sheets seen to at once, about as many as there are threads to see to them.
        const SHEETS: usize = 8;
        let started = Instant::now();
        while !self.dents_waiting.is_empty() {
            let mut sheets: Vec<(ObjectId, Box<DentMesh>, Vec<Dent>)> = Vec::new();
            for dent in std::mem::take(&mut self.dents_waiting) {
                if let Some(sheet) = sheets.iter_mut().find(|sheet| sheet.0 == dent.id) {
                    sheet.2.push(dent);
                } else if sheets.len() == SHEETS {
                    self.dents_waiting.push(dent);
                } else if let Some(mesh) = self.objects.get_mut(dent.id).and_then(|object| object.dent.take()) {
                    sheets.push((dent.id, mesh, vec![dent]));
                }
            }
            let hulls: Vec<Option<Option<Hull>>> = sheets
                .par_iter_mut()
                .map(|(_, mesh, dents)| {
                    let moved = dents.iter().fold(false, |moved, d| mesh.press(d.point, d.dir, d.depth, d.radius, d.seed) | moved);
                    moved.then(|| {
                        mesh.smooth_normals();
                        mesh.collision_hull()
                    })
                })
                .collect();
            for ((id, mesh, _), moved) in sheets.into_iter().zip(hulls) {
                let Some(object) = self.objects.get_mut(id) else { continue };
                let moved = moved.map(|hull| {
                    self.renderer.update_mesh(object.mesh, &mesh.mesh);
                    if let (Some(hull), Some(body)) = (hull, object.body.and_then(|body| self.world.body_mut(body))) {
                        body.shape = Shape::Hull(Arc::new(hull));
                    }
                });
                object.dent = Some(mesh);
                if moved.is_some() {
                    self.tear_through(id);
                }
            }
            if self.can_wait() && started.elapsed() > TIME {
                break;
            }
        }
    }

    /// Parts a dented sheet along where it's torn, once the tear has crossed `TEARS_THROUGH` of its width: across its
    /// length, the way a panel held at its ends is pulled. Each part keeps what was dented of it, and dents and bends on.
    fn tear_through(&mut self, id: ObjectId) {
        let Some(object) = self.objects.get(id) else { return };
        let (Some(handle), Some(dent)) = (object.body, object.dent.as_ref()) else { return };
        if dent.torn().is_empty() {
            return;
        }
        let (lo, hi) = dent.mesh.vertices.iter().map(|v| Vec3::from(v.rest)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let size = hi - lo;
        // its length first, then its width
        let mut axes = [Vec3::X, Vec3::Y, Vec3::Z];
        axes.sort_by(|a, b| size.dot(*b).total_cmp(&size.dot(*a)));
        let (along, across) = (axes[0], axes[1]);
        let (from, to) = dent.torn().iter().fold((f32::MAX, f32::MIN), |(from, to), p| (from.min(p.dot(across)), to.max(p.dot(across))));
        if to - from < TEARS_THROUGH * size.dot(across) {
            return;
        }
        let middle = dent.torn().iter().sum::<Vec3>() / dent.torn().len() as f32;
        let dent = dent.clone();
        let Some(original) = self.world.body(handle).cloned() else { return };
        let Some(pieces) = self.slice_object(id, original.to_world(middle), original.rotation * along) else { return };
        for piece in pieces {
            let Some(at) = self.objects.get(piece).and_then(|o| o.body).and_then(|b| self.world.body(b)).map(|b| original.to_local(b.position)) else { continue };
            let side = (at - middle).dot(along) > 0.0;
            let part = dent.part(|p| ((p - middle).dot(along) > 0.0) == side, at);
            let object = self.objects.get_mut(piece).unwrap();
            self.renderer.remove_mesh(object.mesh);
            object.mesh = self.renderer.create_mesh(&part.mesh);
            object.dent = Some(Box::new(part));
        }
    }

    /// Has the loose pieces there are too many of go on as rubble, those that are least to look at from here first: the solver takes
    /// some 30 us a step over each that's awake, so a shopfront's two and a half thousand bits of glass took a tenth of a second.
    fn thin_out(&mut self) {
        /// The most of them that are awake at once.
        const MOST: usize = 140;
        /// What's heavier than this, kg, pushes other things about too much to be left out.
        const HEAVY: f32 = 60.0;
        self.crowded = false;
        if self.world.awake().len() <= MOST {
            return;
        }
        let eye = self.camera.position;
        let mut loose: Vec<(f32, ObjectId)> = (self.world.awake().iter())
            .filter_map(|&handle| {
                let body = self.world.body(handle)?;
                // what's held, by hand or by a power, is in somebody's group
                if !body.is_dynamic() || body.collision_group != 0 || body.mass() > HEAVY {
                    return None;
                }
                let id = self.object_of(handle)?;
                self.objects.get(id).filter(|o| o.debris || o.goods.is_some())?;
                if !self.is_adrift(handle) {
                    return None;
                }
                Some((body.reach().powi(2) / (1.0 + body.position.distance_squared(eye)), id))
            })
            .collect();
        let Some(over) = loose.len().checked_sub(MOST + 1) else { return };
        self.crowded = true;
        loose.select_nth_unstable_by(over, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(_, id) in &loose[..=over] {
            let Some(object) = self.objects.remove(id) else { continue };
            if let Some(body) = object.body.and_then(|body| self.world.remove_body(body)) {
                self.rubble.take_in(&body, object.mesh, object.detail_origin, object.crack.map(|crack| crack.0));
            }
        }
    }

    /// Whether all something's joined to is other light bits that have come away too: the halves of a cracked plank, but not the half of
    /// a brick that's still in its wall.
    fn is_adrift(&self, body: BodyHandle) -> bool {
        const A_FEW: usize = 24;
        let mut group = vec![body];
        let mut k = 0;
        while k < group.len() {
            for &joint in self.world.body_joints(group[k]) {
                let Some(joint) = self.world.joint(joint) else { continue };
                let other = if joint.a == group[k] { joint.b } else { joint.a };
                if group.contains(&other) {
                    continue;
                }
                if group.len() == A_FEW || !object_on(&self.world, &self.objects, other).is_some_and(|o| o.debris) || self.world.body(other).is_none_or(|b| !b.is_dynamic()) {
                    return false;
                }
                group.push(other);
            }
            k += 1;
        }
        true
    }

    /// With too much about already, a loose bit that breaks goes to crumbs there and then. Whether this one did.
    fn crumbles_away(&mut self, id: ObjectId, dir: Vec3, impact: f32) -> bool {
        let Some(object) = self.objects.get(id).filter(|object| self.crowded && object.debris) else { return false };
        let (Some(handle), Some(destructible)) = (object.body, object.destructible) else { return false };
        let shape = if destructible.is_glass() { Some(GrainShape::Shard) } else { destructible.grains() };
        let Some(shape) = shape.filter(|_| self.is_adrift(handle)) else { return false };
        let Some(body) = self.world.remove_body(handle) else { return false };
        let kick = dir * (impact / body.mass() * 0.3).min(6.0);
        self.rubble.crumble(&mut self.renderer, &body, grain_stuff(destructible), shape, 0.05, kick);
        self.despawn(id);
        true
    }

    /// Steps the game world once, sampling tire rays before the solve.
    pub fn step_physics(&mut self, dt: f32) {
        self.step_physics_frame(dt, true);
    }

    pub(crate) fn step_physics_frame(&mut self, dt: f32, sample_ground: bool) {
        puppet::step(self, dt);
        let start = Instant::now();
        human::step(self, dt);
        self.hear_injuries();
        items::step(self, dt);
        crate::tools::step(self, dt);
        car::step(self, dt);
        electrics::step(self, dt);
        self.cut_glass_approaching(dt);
        racks::step(self, dt);
        let people = start.elapsed().as_secs_f32();
        // how everyone was moving, for when what hit them turns out to have gone through (see below)
        let moving: Vec<Vec<(BodyHandle, Vec3, Vec3)>> = self
            .humans
            .iter()
            .map(|h| h.parts.iter().filter_map(|&p| self.objects.get(p)?.body).filter_map(|b| self.world.body(b).map(|body| (b, body.linear_velocity, body.angular_velocity))).collect())
            .collect();
        let quick: Vec<(BodyHandle, Vec3, Vec3)> =
            self.world.moving().into_iter().filter_map(|h| Some((h, self.world.body(h)?))).filter(|(_, b)| b.mass() < 60.0 && b.linear_velocity.length_squared() > 400.0).map(|(h, b)| (h, b.position, b.linear_velocity)).collect();
        self.thin_out();
        car::sample_ground(self, sample_ground);
        let cars = &mut self.cars;
        self.world.step_with(dt, &mut |step| car::substep(cars, step));
        car::finish_step(cars, &mut self.world);
        items::straighten(self);
        car::effects(self, dt);
        car::hear_cars(self);
        puppet::touched(self);
        let physics = start.elapsed().as_secs_f32();
        let gore = &self.gore;
        self.rubble.step(&self.world, |at| gore.bloody_at(at), dt);
        for mesh in self.rubble.take_unused() {
            self.renderer.remove_mesh(mesh);
        }
        self.gobbets.step(&self.world, &mut self.gore, dt);
        crate::prints::step(self, dt);
        for (at, momentum) in self.rubble.take_knocks(MOST_KNOCKS) {
            self.play_sound(SoundKind::Impact { hard: true }, at, (momentum / 2.0).powf(0.4).clamp(0.1, 0.8));
        }
        self.step_bullets(dt);

        // brittle things break on their single worst hit; ductile ones add up every push this step
        let mut hits: Vec<Hit> = Vec::new();
        let mut loads: Vec<Load> = Vec::new();
        // where each object's entry is, since a collapsing wall raises tens of thousands of events
        let mut load_of: HashMap<ObjectId, usize> = HashMap::default();
        let mut hit_of: HashMap<ObjectId, usize> = HashMap::default();
        let mut bruises: Vec<(ObjectId, Vec3, f32)> = Vec::new();
        let mut burst: Vec<(ObjectId, Vec3, Vec3)> = Vec::new();
        let mut glass_hits: Vec<(usize, ObjectId, BodyHandle, Vec3, Vec3, f32, f32)> = Vec::new();
        let mut spark_flashes: Vec<(Vec3, usize)> = Vec::new();
        let mut knocks: Vec<(f32, Vec3, BodyHandle, BodyHandle)> = Vec::new();
        let human_of: HashMap<ObjectId, usize> =
            self.humans.iter().enumerate().flat_map(|(i, h)| h.parts.iter().map(move |&p| (p, i))).collect();
        for event in self.world.contact_events() {
            // below this a thing is only being set down: 1.5 N·s is a 0.5 kg thing landing at 3 m/s
            if event.impact > 1.5 && event.speed > 0.8 {
                knocks.push((event.impact, event.point, event.a, event.b));
            }
            let car_a = self.world.body(event.a).is_some_and(|b| b.collision_group & car::COLLISION_GROUP != 0);
            let car_b = self.world.body(event.b).is_some_and(|b| b.collision_group & car::COLLISION_GROUP != 0);
            let metal = |body| self.object_of(body).is_some_and(|id| self.cars.iter().any(|car| car.metal_object(id)));
            let (metal_a, metal_b) = (car_a && metal(event.a), car_b && metal(event.b));
            let metal_ground = (car_a && metal_a && !car_b || car_b && metal_b && !car_a) && event.normal.y.abs() > 0.88;
            if (car_a && car_b && (metal_a || metal_b) || metal_ground) && event.sliding_speed > 0.5 && event.force > 100.0 {
                let relative = match (self.world.body(event.a), self.world.body(event.b)) {
                    (Some(a), Some(b)) => b.velocity_at(event.point) - a.velocity_at(event.point),
                    _ => Vec3::ZERO,
                };
                let count = ((event.force * event.sliding_speed / 12_000.0).sqrt().ceil() as usize).min(8);
                let point = event.point + event.normal * 0.01;
                self.gore.sparks(point, relative.normalize_or(event.normal), count);
                if count > 0 {
                    spark_flashes.push((point, count));
                }
            }
            for (glass, human_body, inward) in [(event.a, event.b, event.normal), (event.b, event.a, -event.normal)] {
                let (Some(glass_id), Some(human_id)) = (self.object_of(glass), self.object_of(human_body)) else { continue };
                if !self.objects.get(glass_id).is_some_and(is_sharp_glass) {
                    continue;
                }
                if let Some(&human) = human_of.get(&human_id) {
                    glass_hits.push((human, glass_id, human_body, event.point, inward, event.impulse, event.speed));
                }
            }
            // each body gets pushed away from the other
            for (body, other, push) in [(event.a, event.b, -event.normal), (event.b, event.a, event.normal)] {
                let Some(id) = self.object_of(body) else { continue };
                if self.world.body(body).is_some_and(|b| b.collision_group & car::COLLISION_GROUP != 0) && event.speed > 1.0 {
                    let sharp = self.object_of(other).and_then(|id| self.objects.get(id)).is_some_and(is_sharp_glass);
                    car::part_contact(&mut self.cars, id, 0.5 * event.impact * event.speed, sharp);
                }
                let object = self.objects.get(id).unwrap();
                if object.goods.and_then(|g| self.goods(g as usize)).is_some_and(|g| event.impact > g.bursts_at) {
                    burst.push((id, event.point, push));
                }
                let Some(d) = object.destructible else { continue };
                if let Failure::Dent { .. } = d.failure {
                    let w = event.impact.max(event.impulse);
                    match load_of.get(&id) {
                        Some(&i) => loads[i].add(event.point, push, w),
                        None => {
                            load_of.insert(id, loads.len());
                            loads.push(Load::new(id, event.point, push, w));
                        }
                    }
                    continue;
                }
                let sharp = self
                    .world
                    .body(other)
                    .is_some_and(|b| matches!(b.shape, Shape::Sphere { .. }) || (event.points <= 2 && matches!(b.shape, Shape::Hull(_))));
                let effective = if d.is_glass() { event.impact } else { event.impact * if sharp { 1.75 } else { 1.0 } };
                // glass can give way a little below its rated toughness (see `hit_glass`)
                let threshold = if d.is_glass() { d.toughness * 0.5 } else { d.chips_at(false).unwrap_or(d.toughness) };
                if effective < threshold {
                    if effective > 2.0 && human_of.contains_key(&id) && self.objects.get(id).is_some_and(|o| o.bleeds) {
                        bruises.push((id, event.point, effective));
                    }
                    continue;
                }
                let hit = Hit { id, point: event.point, dir: push, impact: effective, spread: 0.0, speed: event.speed, sharp, by: Some((other, event.impulse)) };
                match hit_of.get(&id) {
                    Some(&i) if hits[i].impact < effective => hits[i] = hit,
                    Some(_) => {}
                    None => {
                        hit_of.insert(id, hits.len());
                        hits.push(hit);
                    }
                }
            }
        }
        knocks.sort_by(|a, b| b.0.total_cmp(&a.0));
        for &(impact, point, a, b) in knocks.iter().take(MOST_KNOCKS) {
            self.play_sound(self.knock_sound(a, b), point, (impact / 20.0).powf(0.4).clamp(0.15, 1.5));
        }
        for (id, point, dir) in burst {
            racks::burst(self, id, point, dir);
        }
        for (id, point, impact) in bruises {
            self.bruise_human(id, point, impact);
        }
        for (point, count) in spark_flashes {
            // Estimate: one frame of local light keeps sparks below the integrated-GPU budget.
            self.flash(point, Vec3::new(1.0, 0.42, 0.08), count as f32 * 1.5, 0.45, 1.0 / 60.0);
        }
        for (human, glass_id, human_body, point, inward, impulse, speed) in glass_hits {
            let (Some(gb), Some(hb)) = (
                self.objects.get(glass_id).and_then(|o| o.body).and_then(|b| self.world.body(b)),
                self.world.body(human_body),
            ) else { continue };
            let rel_v = gb.velocity_at(point) - hb.velocity_at(point);
            let v_n = speed.max(rel_v.dot(inward)).max(0.0);
            let v_t = (rel_v - inward * rel_v.dot(inward)).length();
            if v_n >= 0.3 || v_t >= 0.4 {
                self.cut_with_glass(human, glass_id, human_body, point, inward, rel_v, v_n, impulse);
            }
        }
        self.cut_glass_sliding(&moving);
        for load in loads {
            let Some(body) = self.objects.get(load.id).and_then(|o| o.body).and_then(|b| self.world.body(b)) else { continue };
            // standing on the ground isn't a crash
            let weight = body.mass() * self.world.gravity.length() * dt;
            let push = load.total - weight;
            if push > 0.0 && load.total > 0.0 {
                let spread = (load.max - load.min).length() * 0.5;
                let dir = load.dir.normalize_or_zero();
                hits.push(Hit { id: load.id, point: load.point / load.total, dir, impact: push, spread, speed: 0.0, sharp: false, by: None });
            }
        }
        // only stonework still bedded in a structure chips from a knock; rubble tumbling about
        // breaks or doesn't. Worst blows first, and only so many a step, or one blast would
        // shatter a whole building into gravel in a single frame
        hits.append(&mut self.hits_over);
        hits.sort_by(|a, b| b.impact.total_cmp(&a.impact));
        // and in play only for so long a step: past that what's loose is left whole, and what isn't waits for the next
        const BREAKING_TAKES: Duration = Duration::from_millis(3);
        let breaking = Instant::now();
        let mut chips_left = CHIPS_PER_STEP;
        let mut breaks_left = BREAKS_PER_STEP;
        let mut been_through: Vec<BodyHandle> = Vec::new();
        for hit in hits {
            let Some(object) = self.objects.get(hit.id) else { continue };
            let Some(d) = object.destructible else { continue };
            let breaks = hit.impact >= d.toughness && !matches!(d.failure, Failure::Dent { .. });
            if breaks && breaks_left == 0 {
                continue;
            }
            if breaks && !object.bleeds && self.can_wait() && breaking.elapsed() > BREAKING_TAKES {
                if !object.debris {
                    self.hits_over.push(Hit { by: None, ..hit });
                }
                continue;
            }
            breaks_left -= breaks as usize;
            if d.is_glass() {
                let laminate = matches!(d.failure, Failure::Laminate { .. });
                let car = object.body.and_then(|b| self.world.body(b)).map_or(0, |b| b.collision_group);
                // what tears a windscreen leaves a hole its own size; other glass breaks up by itself
                let caliber = match hit.by.and_then(|(by, _)| self.world.body(by)).map(|b| &b.shape) {
                    Some(Shape::Sphere { radius }) if laminate && hit.impact >= d.tears_at() => radius * 2.0,
                    _ => 0.0,
                };
                if self.hit_glass(hit.id, hit.point, hit.dir, hit.impact, Some(hit.speed), caliber) && laminate && self.objects.get(hit.id).is_none() {
                    self.through_laminate(hit, car);
                }
            } else if hit.impact >= d.toughness || matches!(d.failure, Failure::Dent { .. }) {
                if let Some(h) = self.human_of(hit.id) {
                    // whoever's played is bruised, and no more, by what they run into or are pressed between
                    if let Some(steadied) = self.humans[h].steadied.as_ref().filter(|_| self.humans[h].mind.stance == crate::Stance::Up) {
                        let came = if hit.by.is_some() { steadied.not_their_doing(hit.speed, hit.dir, self.time) } else { 0.0 };
                        if hit.impact * came < d.toughness {
                            self.bruise_human(hit.id, hit.point, hit.impact * came);
                            continue;
                        }
                    }
                    // quick as it is, the solver has it meet everything it'll pass near this step. It went through
                    // whatever it met hardest
                    if hit.by.is_some_and(|(by, _)| been_through.contains(&by)) {
                        continue;
                    }
                    // a small thing going fast goes through by the energy it brings to each square meter it lands on,
                    // whatever the push comes to
                    let energy = hit.by.and_then(|(by, _)| self.world.body(by)).filter(|b| b.is_dynamic() && b.mass() < 60.0).map(|b| {
                        // how wide a ball of the same stuff and weight would be
                        let across = (b.mass() / b.density * 3.0 / (4.0 * std::f32::consts::PI)).cbrt();
                        (0.5 * b.mass() * hit.speed * hit.speed / (std::f32::consts::PI * across * across), across)
                    });
                    // flesh takes what it took to burst it and no more. The solver stopped what hit them dead and
                    // gave them all it had, so they get the rest back off it
                    // a skull's a shell with nothing but brain behind it
                    let head = self.humans[h].flesh.pieces.iter().any(|p| p.object == hit.id && p.segment == 3);
                    let takes = if head { THROUGH_FLESH * 0.35 } else { THROUGH_FLESH };
                    let through = (d.toughness * flesh::SMASH / hit.impact).min(energy.map_or(f32::MAX, |e| 1.0 - (1.0 - takes / e.0).max(0.0).sqrt()));
                    if let Some((by, impulse)) = hit.by.filter(|_| through < 1.0 && energy.is_some()) {
                        for &(body, linear, angular) in &moving[h] {
                            if let Some(b) = self.world.body_mut(body) {
                                b.linear_velocity = linear.lerp(b.linear_velocity, through);
                                b.angular_velocity = angular.lerp(b.angular_velocity, through);
                            }
                        }
                        if let Some(b) = self.world.body_mut(by) {
                            let at = b.position;
                            b.apply_impulse(hit.dir * impulse.min(b.mass() * hit.speed) * (1.0 - through), at);
                        }
                    }
                    if let Some((density, across)) = energy.filter(|e| e.0 > takes) {
                        // at least as much as it's wide, and what it throws aside
                        let wide = (across * 1.3 / 0.045).powi(3).min(20.0);
                        let flight = quick.iter().find(|q| hit.by.is_some_and(|b| b.0 == q.0)).and_then(|&(by, was, velocity)| {
                            // the solver may have met several parts of them, and turned it aside off each
                            let body = self.world.body_mut(by)?;
                            let way = velocity.normalize();
                            body.linear_velocity = velocity * (1.0 - through);
                            body.position = was + way * (body.position - was).dot(way);
                            Some((body.position, way, across))
                        });
                        self.queue_smash(h, hit.id, hit.point, hit.dir, wide.max(density / takes * 0.3), flight);
                        // there's a hole where it's going now, though what they collide with doesn't know it
                        let theirs = self.humans[h].parts.iter().filter_map(|&p| self.objects.get(p)?.body);
                        been_through.extend(hit.by.map(|b| b.0));
                        let bodies = theirs.chain(hit.by.map(|b| b.0)).collect();
                        self.pass_through(bodies, THROUGH_GROUP + h as u32, 0.12);
                        continue;
                    }
                    self.damage_area(hit.id, hit.point, hit.dir, hit.impact, hit.spread);
                    continue;
                }
                let broke = self.damage_area(hit.id, hit.point, hit.dir, hit.impact, hit.spread);
                // the solver stopped whatever hit it as if it would hold. If it burst instead, the
                // thing goes on through with what breaking it didn't use up
                if let Some((by, impulse)) = hit.by.filter(|_| broke && matches!(d.failure, Failure::Crumble { .. })) {
                    if let Some(b) = self.world.body_mut(by).filter(|b| b.is_dynamic()) {
                        // no more than it came with, or a chip pinched between two stones would be
                        // given all they press on it with and fly off like a bullet
                        let left = impulse.min(b.mass() * hit.speed) - d.toughness;
                        let at = b.position;
                        if left > 0.0 {
                            b.apply_impulse(hit.dir * left, at);
                        }
                    }
                }
            } else if chips_left > 0 && object.body.is_some_and(|b| self.world.has_joints(b)) && d.chips_at(hit.sharp).is_some_and(|t| hit.impact >= t) {
                chips_left -= 1;
                self.chip(hit.id, hit.point, hit.dir, hit.impact);
            }
        }

        // severed limbs and stumps keep pumping blood
        for joint in self.world.take_broken_joints() {
            if tear::came_apart(self, &joint) || human::dislocate(self, joint) {
                continue;
            }
            for (body, local) in [(joint.a, joint.local_a), (joint.b, joint.local_b)] {
                let Some(id) = self.object_of(body) else { continue };
                if self.objects.get(id).unwrap().bleeds {
                    self.gore.attach_bleeder(body, local, local.normalize_or(Vec3::Y), 6.0);
                    let point = self.world.body(body).unwrap().to_world(local);
                    self.gore.burst(point, 0.3);
                }
            }
        }
        let mut still_moving = Vec::new();
        for id in std::mem::take(&mut self.grit_pending) {
            let Some(handle) = self.objects.get(id).and_then(|o| o.body) else { continue };
            let Some(body) = self.world.body(handle) else { continue };
            if self.world.has_joints(handle) || !body.is_sleeping() {
                still_moving.push(id);
                continue;
            }
            // a chip come to rest on a wall or a fallen stone lies on something that can still move. Fixed in place,
            // it would be a wedge the building is stuck on and thrown off when it next stirs, so only what lies on
            // fixed ground, or on other chips settling like it, is fixed
            let (lo, hi) = body.aabb();
            let mut on_moving = false;
            self.world.query_aabb(lo - Vec3::splat(0.01), hi + Vec3::splat(0.01), |other| {
                let chip = |b: &Body| b.mass() < 0.45 && !self.world.has_joints(other);
                on_moving |= other != handle && self.world.body(other).is_some_and(|b| b.is_dynamic() && !chip(b));
            });
            if on_moving {
                continue;
            }
            self.world.set_static(handle);
            if let Some(obj) = self.objects.get_mut(id) {
                if !obj.destructible.is_some_and(|d| d.is_glass()) {
                    obj.destructible = None;
                }
            }
            self.grit_settled.push_back(id);
            while self.grit_settled.len() > MAX_SETTLED_GRIT {
                if let Some(oldest) = self.grit_settled.pop_front() {
                    self.despawn(oldest);
                }
            }
        }
        let mut idx = 0;
        while still_moving.len() > MAX_PENDING_GRIT && idx < still_moving.len() {
            let id = still_moving[idx];
            let removable = self.objects.get(id).and_then(|o| o.body).is_some_and(|h| {
                !self.world.has_joints(h) && self.world.body(h).is_some_and(|b| b.mass() < 0.05)
            });
            if removable {
                still_moving.remove(idx);
                self.despawn(id);
            } else {
                idx += 1;
            }
        }
        self.grit_pending = still_moving;
        let total = start.elapsed().as_secs_f32();
        self.timings.people += people;
        self.timings.physics += physics - people;
        self.timings.stepping = self.world.times;
        self.timings.damage += total - physics;
    }

    /// `dt` is game time, so effects slow down with everything else.
    /// Follows a car's floor after physics, shortening the camera boom at obstructions.
    pub fn chase_car(&mut self, car: usize) {
        self.chase = Some(car);
    }

    pub(crate) fn render(&mut self, dt: f32) {
        if let Some((body, at)) = self.eyes.take().and_then(|(b, at)| Some((self.world.body(b)?, at))) {
            self.camera.position = body.to_world(at);
        }
        if let Some(car) = self.chase.take().and_then(|i| self.cars.get(i)) {
            if let Some((target, turn)) = car.place(self, Vec3::new(0.0, 1.0, 0.4)) {
                let boom = Vec3::Y * 1.6 - turn * Vec3::Z * 5.3;
                let away = boom.normalize();
                let distance = self.world.raycast_filtered(target, away, boom.length(), |_, b| b.collision_group != car.group)
                    .map_or(boom.length(), |hit| (hit.distance - 0.15).max(0.15));
                self.camera.position = target + away * distance;
                self.camera.yaw = away.x.atan2(away.z);
                self.camera.pitch = (-away.y).asin();
                // seen from behind the car, the driver's head is drawn whole
                self.renderer.set_hidden_head_meshes(None, None);
            }
        }
        // Blood's moved on while the last picture's being handed over, below, unless every step has to be seen to the end of
        let bleeds_beside = self.can_wait();
        if dt > 0.0 && !bleeds_beside {
            let bled = bleed(&mut self.humans, &mut self.gore, &self.objects, &self.world, self.time, dt, Some(dt), None);
            self.show_bled(bled);
        }
        let mut restains_beside = None;
        if dt > 0.0 {
            self.bones.clear();
            self.figure_items.clear();
            puppet::draw(self);
            let skin = Instant::now();
            let at_once = self.fixed_steps > 0;
            let can_wait = self.can_wait();
            let mut remade = vec![false; self.humans.len()];
            if can_wait {
                opening::finish(self).into_iter().for_each(|h| remade[h] = true);
            }
            for human in &mut self.humans {
                human.flesh.opening.beside = can_wait;
                if !can_wait {
                    human.flesh.draw_walls(at_once);
                }
            }
            // skin is built again only when it changes, blood landing on it a few times a second at
            // most; every frame it just follows its bones on the graphics card
            let restain = self.skin_stained && self.time - self.restained >= RESTAIN_EVERY;
            let stain_pick = if restain && !self.humans.is_empty() {
                let n = self.humans.len();
                (0..n).map(|k| (self.restain_next + k) % n).find(|&i| self.humans[i].flesh.stained)
            } else {
                None
            };
            if let Some(picked) = stain_pick {
                self.restain_next = (picked + 1) % self.humans.len();
            }
            let mut changed: Vec<SkinJob> = Vec::new();
            let mut restained = None;
            let mut walls_changed: Vec<SkinJob> = Vec::new();
            let mut hung: Vec<(Vec<Mat4>, Vec<usize>, f32)> = Vec::new();
            let zoomed = (self.camera.fov_y * 0.5).tan() / figure::VIEW;
            for (i, human) in self.humans.iter_mut().enumerate() {
                human.flesh.opened += remade[i] as u32;
                if human.stowed {
                    hung.push((Vec::new(), Vec::new(), f32::MAX));
                    continue;
                }
                let flesh = &human.flesh;
                let mut transforms: Vec<Option<Mat4>> =
                    flesh.pieces.iter().map(|p| self.objects.get(p.object).and_then(|o| o.body).and_then(|b| self.world.body(b)).map(|b| b.transform())).collect();
                let Some(mesh) = self.objects.get(flesh.mesh).map(|o| o.mesh) else {
                    hung.push((Vec::new(), Vec::new(), f32::MAX));
                    continue;
                };
                // which pieces a joint still holds together, so skin only tears where one has given
                let piece_of = |body| flesh.pieces.iter().position(|p| self.objects.get(p.object).and_then(|o| o.body) == Some(body));
                let joints: Vec<(usize, usize, Vec3, Vec3)> =
                    human.joints.iter().filter_map(|&j| self.world.joint(j)).filter_map(|j| Some((piece_of(j.a)?, piece_of(j.b)?, j.local_a, j.local_b))).collect();
                let mut joined: Vec<(usize, usize)> = joints.iter().map(|j| (j.0, j.1)).collect();
                for (p, t) in transforms.iter().enumerate() {
                    if t.is_none() {
                        joined.push((usize::MAX, p));
                    }
                }
                let fixed: Vec<usize> = [6, 12].into_iter().chain([9, 15].into_iter().enumerate().filter(|&(hand, _)| human.grips(hand)).map(|h| h.1)).collect();
                Flesh::close_up(&mut transforms, &joints, &fixed);
                let bones = flesh.bones(&transforms);
                let away = transforms.first().copied().flatten().map_or(f32::MAX, |t| t.w_axis.truncate().distance(self.camera.position));
                // someone far enough off with nothing the matter with them is drawn as a figure, and so is someone hurt
                // until their face and hair, which take a while, are made to draw them whole from
                let unmarked = human.unmarked();
                let faced = flesh.face.get().is_some();
                let coarse = away * zoomed > if !unmarked { if faced { f32::MAX } else { 5.0 } } else if human.coarse { puppet::OWN_SKIN.0 } else { puppet::OWN_SKIN.1 };
                if !faced && (!unmarked || coarse && away * zoomed < puppet::READY.0) && human.features.is_none() {
                    let (template, looks) = (flesh.template.clone(), flesh.looks);
                    human.features = Some(later(true, move || Features::new(&template, &looks)));
                }
                if let Some(features) = human.features.take() {
                    if at_once {
                        features.wait();
                    }
                    match features.take() {
                        Ok(features) => drop(flesh.face.set(features)),
                        Err(features) => human.features = Some(features),
                    }
                }
                human.coarse = coarse;
                let afar = (!coarse && !unmarked && faced).then(|| human.afar.mesh(flesh, &joined, &bones, (away * zoomed, dt), &mut self.renderer, at_once)).flatten();
                if (coarse || afar.is_some()) != human.stood_for {
                    human.stood_for = !human.stood_for;
                    for object in [flesh.mesh, flesh.walls_object].into_iter().chain(flesh.clothes.iter().filter_map(|w| w.object)) {
                        if let Some(object) = self.objects.get_mut(object) {
                            object.hidden = human.stood_for;
                        }
                    }
                }
                if coarse {
                    hung.push((Vec::new(), Vec::new(), f32::MAX));
                    let level = figure::level(away * zoomed, human.level);
                    human.level = Some(level);
                    if let Some(mesh) = self.figures.mesh(&mut self.renderer, &human.figure, level, at_once) {
                        let root = Mat4::from_translation(bones[0].transform_point3(Vec3::Y * 0.93) - Vec3::Y * 0.93 * flesh.scale);
                        let inward = root.inverse();
                        let first = figure::hang(&human.figure.tints, bones.iter().take(if level == 0 { figure::BONES } else { 16 }).map(|b| inward * *b), &mut self.bones);
                        self.figure_items.push(DrawItem { mesh, transform: root, detail_origin: Vec3::ZERO, anatomy: None, crack_front: DrawItem::NO_CRACK, skin: Vec4::ZERO, hangs: Some(first) });
                    }
                    continue;
                }
                if let Some((afar, whole)) = afar.zip(self.objects.get(flesh.mesh)) {
                    self.renderer.set_bones(afar, bones.clone());
                    self.figure_items.push(DrawItem { mesh: afar, transform: Mat4::IDENTITY, detail_origin: Vec3::ZERO, anatomy: whole.anatomy, crack_front: DrawItem::NO_CRACK, skin: whole.skin, hangs: None });
                }
                let then = self.skin_cache.iter().find(|c| can_wait && c.0 == flesh.mesh).map(|c| c.1);
                let drawn = then.map_or_else(|| bones.clone(), |then| human.flesh.drawn_bones(&bones, then));
                let flesh = &human.flesh;
                if let Some(walls_mesh) = self.objects.get(flesh.walls_object).map(|o| o.mesh) {
                    self.renderer.set_bones(walls_mesh, drawn.clone());
                }
                self.renderer.set_bones(mesh, drawn);
                hung.push((bones, flesh.groups(&joined), away));
                let same = self.skin_cache.iter().any(|c| c.0 == flesh.mesh && c.1 == flesh.pieces.len() && c.2 == joined);
                // a bruise coming up, or blood drying, changes only how the skin looks there
                let restains = stain_pick == Some(i) && flesh.shown.is_some();
                if stain_pick == Some(i) {
                    human.flesh.restains += 1;
                    human.flesh.clothes.iter_mut().for_each(|worn| worn.stained = true);
                }
                let flesh = &human.flesh;
                if can_wait {
                    human.flesh.begin_opening(joined, stain_pick == Some(i) && !restains || !same, self.renderer.maker());
                    restained = restained.or(restains.then_some(i));
                    continue;
                }
                if flesh.changed || (stain_pick == Some(i) && !restains) || !same {
                    changed.push((i, joined.clone()));
                } else if restains {
                    restained = Some(i);
                }
                if flesh.walls_changed || !same {
                    walls_changed.push((i, joined));
                }
            }
            // loose clothes swing by themselves, for those near enough to see it; out of the picture they're left as they were
            const SWINGS: f32 = 5.0;
            let size = self.window.inner_size();
            let high = (self.camera.fov_y * 0.5).tan();
            let wide = high * size.width.max(1) as f32 / size.height.max(1) as f32;
            let (eye, ahead, right, up) = (self.camera.position, self.camera.forward(), self.camera.right(), self.camera.right().cross(self.camera.forward()));
            // further out of its sides than any of them reaches from the hips
            let behind = |bones: &[Mat4]| {
                const REACH: f32 = 1.2;
                bones.first().is_some_and(|hips| {
                    let to = hips.transform_point3(Vec3::Y) - eye;
                    let deep = to.dot(ahead);
                    let past = |across: f32, edge: f32| (across.abs() - deep * edge) / (1.0 + edge * edge).sqrt() > REACH;
                    deep < -REACH || past(to.dot(right), wide) || past(to.dot(up), high)
                })
            };
            let gravity = self.world.gravity;
            for (i, _) in &changed {
                remade[*i] = true;
                self.humans[*i].flesh.opened += 1;
            }
            if can_wait {
                let swings: Vec<Option<bool>> = hung.iter().map(|(bones, _, off)| (*off < SWINGS).then(|| behind(bones))).collect();
                self.swing(&hung, &remade, &swings, dt);
            }
            let draped: Vec<(ObjectId, Option<MeshData>, Option<usize>)> = self
                .humans
                .par_iter_mut()
                .zip(&hung)
                .enumerate()
                .filter(|(_, (_, (bones, _, _)))| !can_wait && !bones.is_empty())
                .flat_map(|(i, (human, (bones, group, off)))| {
                    let (scale, remade, behind, seen) = (human.flesh.scale, remade[i], behind(bones), !human.stood_for);
                    human.flesh.clothes.par_iter_mut().filter_map(move |w| {
                        let object = w.object?;
                        if *off < SWINGS {
                            // hung still on someone who hasn't moved, it's left as it was drawn
                            if !remade && !w.still && (behind || w.rests(bones)) {
                                return Some((object, None, None));
                            }
                            return (dt > 0.0 || remade || w.still).then(|| (object, Some(w.step(bones, group, scale, gravity, dt)), None));
                        }
                        Some((object, (remade || !w.still || w.stained && seen).then(|| w.hang_still(group)), Some(i)))
                    })
                })
                .collect();
            for (object, mesh, on) in draped {
                let Some(drawn) = self.objects.get(object).map(|o| o.mesh) else { continue };
                if let Some(mesh) = mesh {
                    self.renderer.update_mesh(drawn, &mesh);
                }
                self.renderer.set_bones(drawn, on.map_or(vec![Mat4::IDENTITY], |i| hung[i].0.clone()));
            }
            crate::gut::step(self, dt);
            let (meshes, wall_meshes): (Vec<(MeshData, flesh::Shown)>, Vec<MeshData>) = rayon::join(
                || changed.par_iter().map(|(i, joined)| self.humans[*i].flesh.mesh_shown(joined)).collect(),
                || walls_changed.par_iter().map(|(i, joined)| self.humans[*i].flesh.walls_mesh(joined)).collect(),
            );
            for ((i, joined), (mesh, shown)) in changed.into_iter().zip(meshes) {
                let flesh = &mut self.humans[i].flesh;
                (flesh.stained, flesh.changed) = (false, false);
                if let Some(object) = self.objects.get(flesh.mesh) {
                    self.renderer.update_mesh(object.mesh, &mesh);
                }
                flesh.keep_shown(shown, mesh.vertices);
                let (mesh, pieces) = (flesh.mesh, flesh.pieces.len());
                self.skin_drawn(mesh, pieces, joined);
            }
            if can_wait {
                restains_beside = restained;
            } else if let Some(stretch) = restained.and_then(|i| self.humans[i].flesh.restain()) {
                self.show_restained(restained.unwrap(), stretch);
            }
            for ((i, _), mesh) in walls_changed.into_iter().zip(wall_meshes) {
                self.humans[i].flesh.walls_changed = false;
                let flesh = &self.humans[i].flesh;
                if let Some(object) = self.objects.get(flesh.walls_object) {
                    self.renderer.update_mesh(object.mesh, &mesh);
                }
            }
            if restain {
                self.skin_stained = self.humans.iter().any(|h| h.flesh.stained);
                self.restained = self.time;
            }
            self.timings.skin += skin.elapsed().as_secs_f32();
        }
        let gather = Instant::now();
        self.flashes.retain_mut(|f| {
            f.life -= dt;
            f.life > 0.0
        });

        self.roughen();
        self.make_dents();
        self.settle_built();
        self.redraw_pictures();
        racks::redraw(self);
        // a town is tens of thousands of things, each placed where its body is: a millisecond a frame done one at a time
        let drawn: Vec<&Object> = self.objects.iter().map(|(_, o)| o).filter(|o| o.tire_surface.is_none() && !o.hidden).collect();
        let (world, time) = (&self.world, self.time);
        drawn
            .par_iter()
            .with_min_len(1024)
            .map(|o| DrawItem {
                mesh: o.mesh,
                transform: o.body.and_then(|b| world.body(b)).map_or(o.transform, |b| b.transform()),
                detail_origin: o.detail_origin,
                anatomy: o.anatomy,
                crack_front: o.crack.map_or(DrawItem::NO_CRACK, |(at, since)| at.extend(CRACK_SPEED * (time - since))),
                skin: o.skin,
                hangs: None,
            })
            .collect_into_vec(&mut self.draw_items);
        self.draw_items.extend_from_slice(&self.figure_items);
        self.rubble.draw(self.camera.position, self.share, &mut self.draw_items);
        self.gobbets.draw(self.camera.position, self.share, &mut self.draw_items);
        crate::tools::draw_frame(self);
        self.racks.draw(self.camera.position, &mut self.draw_items);
        let mut lights = self.lights.clone();
        lights.extend(electrics::lights(self));
        lights.extend(car::lights(self));
        // every pixel pays for every light, so only the nearest few are drawn
        let eye = self.camera.position;
        lights.sort_by(|a, b| (a.position.distance(eye) - a.radius).total_cmp(&(b.position.distance(eye) - b.radius)));
        lights.truncate(MOST_LIGHTS);
        lights.extend(self.flashes.iter().map(|f| PointLight { intensity: f.light.intensity * f.life / f.duration, ..f.light }));
        lights.append(&mut self.extra_lights);
        if let Some(sound) = &self.sound {
            sound.set_listener(self.camera.position, self.camera.right(), self.camera.forward());
        }
        let decals = self.gore.decals(&self.world);
        let mut particles = self.gore.particles();
        // motion streaks show how far something moves on screen, which slow motion shortens; a length of a stream
        // carries the length itself there, which it doesn't
        for p in particles.iter_mut().filter(|p| p.softness > -0.5) {
            p.velocity *= self.time_scale;
        }
        particles.extend(self.extra_particles.drain(..).map(|p| Particle { velocity: p.velocity * self.time_scale, ..p }));
        particles.extend(self.bullets.iter().map(|b| {
            let velocity = b.velocity * self.time_scale;
            let radius = b.round.caliber * 0.5;
            // the same light smeared over a longer streak, so a fast bullet is barely there
            let alpha = radius / (radius + velocity.length() * 0.005);
            Particle { position: b.position, radius, velocity, softness: 0.0, color: Vec4::new(0.45, 0.32, 0.15, alpha) }
        }));

        self.timings.gather += gather.elapsed().as_secs_f32();
        let turned_rooms: Vec<(Room, f32)> = self.turned_rooms.iter().chain(&self.squares.rooms).copied().collect();
        let draw = Instant::now();
        let frame = Frame {
            camera: &self.camera,
            sun: self.sun,
            time: self.time,
            items: &self.draw_items,
            bones: &self.bones,
            decals: &decals,
            particles: &particles,
            lights: &lights,
            rooms: &self.rooms,
            turned_rooms: &turned_rooms,
            ui: &self.ui.quads,
        };
        // it runs at centimetres a second, and thirty times a second is as often as that's seen to move
        const SOAKS_EVERY: f32 = 0.02;
        self.soaked_for += dt;
        let soaks = (self.soaked_for > SOAKS_EVERY).then_some(self.soaked_for);
        let renderer = &mut self.renderer;
        let (humans, gore, objects, world, time) = (&mut self.humans, &mut self.gore, &self.objects, &self.world, self.time);
        let (_, bled) = rayon::join(
            || renderer.render(&frame),
            || (dt > 0.0 && bleeds_beside).then(|| bleed(humans, gore, objects, world, time, dt, soaks, restains_beside)),
        );
        let took = draw.elapsed().as_secs_f32();
        self.timings.draw += took;
        // it hasn't waited for the window while there was still blood to see to
        let busy = bled.as_ref().map_or(0.0, |b| b.bleeding + b.soaking);
        self.timings.waiting += self.renderer.waited().min((took - busy).max(0.0));
        if let Some(bled) = bled {
            self.show_bled(bled);
        }
        self.ui.quads.clear();
        self.timings.frames += 1;
    }

    fn show_bled(&mut self, bled: Bled) {
        self.timings.blood += bled.bleeding;
        self.timings.soak += bled.soaking;
        self.timings.slowest_soak = self.timings.slowest_soak.max(bled.soaking);
        if let Some((stained, tick)) = bled.soaked {
            self.soaked_for = 0.0;
            self.skin_stained |= stained;
            flesh::show_film(self, tick);
        }
        if let Some((i, stretch)) = bled.restained {
            self.show_restained(i, stretch);
        }
    }

    fn show_restained(&mut self, i: usize, stretch: Range<usize>) {
        let flesh = &self.humans[i].flesh;
        let mesh = self.objects.get(flesh.mesh).map(|o| o.mesh);
        if let (Some((first, vertices)), Some(mesh)) = (flesh.restained(stretch), mesh) {
            self.renderer.update_vertices(mesh, first, vertices);
        }
    }

    fn on_glass_cut_cooldown(&self, human: usize, glass: ObjectId) -> bool {
        self.glass_cut_cooldown.iter().any(|&(h, g, until)| h == human && g == glass && until > self.time)
    }

    fn cut_glass_approaching(&mut self, dt: f32) {
        self.glass_cut_cooldown.retain(|&(_, _, until)| until > self.time);
        self.glass_cuts = 0;
        if self.humans.is_empty() {
            return;
        }
        let mut fast_glass: Vec<(ObjectId, BodyHandle)> = self
            .world
            .moving()
            .into_iter()
            .filter_map(|h| {
                let b = self.world.body(h)?;
                let id = self.object_of(h).filter(|&id| self.objects.get(id).is_some_and(is_sharp_glass))?;
                (b.linear_velocity.length() + b.angular_velocity.length() * b.reach() >= 2.5).then_some((id, h))
            })
            .collect();
        fast_glass.sort_unstable_by_key(|glass| glass.0.index());

        // each shard and each moving part is tested on its own against what's beside it, and a
        // crowd of shards makes that slow, so they're shared out
        let (world, objects, cooldowns, time) = (&self.world, &self.objects, &self.glass_cut_cooldown, self.time);
        let cooling = move |human: usize, glass: ObjectId| cooldowns.iter().any(|&(h, g, until)| h == human && g == glass && until > time);
        let human_of: HashMap<ObjectId, usize> = self.humans.iter().enumerate().flat_map(|(i, h)| h.parts.iter().map(move |&p| (p, i))).collect();
        let human_of = &human_of;
        let object_of = move |body: BodyHandle| {
            let id = ObjectId::from_bits(world.body(body)?.user_data);
            (objects.get(id)?.body == Some(body)).then_some(id)
        };
        let mut pending: Vec<(usize, ObjectId, BodyHandle, Vec3, Vec3, Vec3, f32)> = through(&fast_glass, 32, |&(glass_id, glass_handle)| {
            let found = world.body(glass_handle).and_then(|glass_body| match &glass_body.shape {
                Shape::Hull(glass_hull) => Some((glass_body, glass_hull)),
                _ => None,
            });
            let mut nearby = Vec::new();
            if let Some((glass_body, _)) = found {
                let (lo, hi) = glass_body.aabb();
                let sweep = glass_body.linear_velocity * dt * 1.5;
                world.query_aabb(lo.min(lo + sweep) - 0.02, hi.max(hi + sweep) + 0.02, |b| nearby.push(b));
                nearby.sort_unstable();
                nearby.dedup();
            }
            nearby.into_iter().filter_map(move |human_handle| {
                let (glass_body, glass_hull) = found?;
                let human = *human_of.get(&object_of(human_handle)?)?;
                if cooling(human, glass_id) {
                    return None;
                }
                let human_body = world.body(human_handle)?;
                let rel_v = glass_body.linear_velocity - human_body.linear_velocity;
                let rel_speed = rel_v.length();
                let contact = if rel_speed >= 1.0 {
                    let dir = rel_v / rel_speed;
                    let lead = glass_body.to_world(glass_hull.support(glass_body.rotation.inverse() * dir));
                    world
                        .raycast_filtered(lead - dir * 0.02, dir, rel_speed * dt * 1.5 + 0.04, |b, _| b == human_handle)
                        .filter(|h| h.distance > 0.0)
                        .map(|h| (h.point, if h.normal != Vec3::ZERO { -h.normal } else { dir }))
                        .or_else(|| glass_human_contact(glass_body, human_body, 0.015))
                } else {
                    glass_human_contact(glass_body, human_body, 0.015)
                };
                let (point, inward) = contact?;
                let pt_rel_v = glass_body.velocity_at(point) - human_body.velocity_at(point);
                let v_n = pt_rel_v.dot(inward).max(0.0);
                (v_n >= 0.5 || pt_rel_v.length() >= 2.5).then_some((human, glass_id, human_handle, point, inward, pt_rel_v, v_n))
            })
        });

        let parts: Vec<(usize, BodyHandle)> = self
            .humans
            .iter()
            .enumerate()
            .flat_map(|(human, h)| h.parts.iter().filter_map(move |&part_id| Some((human, objects.get(part_id)?.body?))))
            .filter(|&(_, part)| world.body(part).is_some_and(|b| b.linear_velocity.length() >= 2.0))
            .collect();
        let from_parts: Vec<(usize, ObjectId, BodyHandle, Vec3, Vec3, Vec3, f32)> = through(&parts, 32, |&(human, human_handle)| {
            let found = world.body(human_handle).and_then(|human_body| match &human_body.shape {
                Shape::Hull(human_hull) if human_body.is_dynamic() && !human_body.is_sleeping() && human_body.linear_velocity.length() >= 2.0 => Some((human_body, human_hull)),
                _ => None,
            });
            let mut nearby = Vec::new();
            if let Some((human_body, _)) = found {
                let (lo, hi) = human_body.aabb();
                let sweep = human_body.linear_velocity * dt * 1.5;
                world.query_aabb(lo.min(lo + sweep) - 0.02, hi.max(hi + sweep) + 0.02, |b| nearby.push(b));
                nearby.sort_unstable();
                nearby.dedup();
            }
            nearby.into_iter().filter_map(move |glass_handle| {
                let (human_body, human_hull) = found?;
                let v_h = human_body.linear_velocity;
                let speed = v_h.length();
                let dir = v_h / speed;
                let glass_id = object_of(glass_handle)?;
                if !objects.get(glass_id).is_some_and(is_sharp_glass) || cooling(human, glass_id) {
                    return None;
                }
                let glass_body = world.body(glass_handle)?;
                if glass_body.is_dynamic() && !world.has_joints(glass_handle) {
                    return None;
                }
                let lead = human_body.to_world(human_hull.support(human_body.rotation.inverse() * dir));
                let hit = world.raycast_filtered(lead - dir * 0.02, dir, speed * dt * 1.5 + 0.04, |b, _| b == glass_handle);
                let (point, inward) = hit.map(|h| (h.point, -dir)).or_else(|| glass_human_contact(glass_body, human_body, 0.015))?;
                let rel_v = glass_body.velocity_at(point) - human_body.velocity_at(point);
                let v_n = rel_v.dot(inward).max(0.0);
                Some((human, glass_id, human_handle, point, inward, rel_v, v_n))
            })
        });
        pending.extend(from_parts);

        for (human, glass_id, human_handle, point, inward, rel_v, v_n) in pending {
            self.cut_with_glass(human, glass_id, human_handle, point, inward, rel_v, v_n, 0.0);
        }
    }

    fn cut_glass_sliding(&mut self, moving_before: &[Vec<(BodyHandle, Vec3, Vec3)>]) {
        if self.humans.is_empty() {
            return;
        }
        // every moving part of a person against every shard beside it; parts are independent and a
        // crowd of shards makes each part's test slow
        let mut moving_parts = Vec::new();
        for (human, h) in self.humans.iter().enumerate() {
            let pre_vels = moving_before.get(human).map(Vec::as_slice).unwrap_or(&[]);
            for &part_id in &h.parts {
                let Some(human_handle) = self.objects.get(part_id).and_then(|o| o.body) else { continue };
                let Some(human_body) = self.world.body(human_handle) else { continue };
                if !human_body.is_dynamic() || human_body.is_sleeping() {
                    continue;
                }
                let (pre_lin, pre_ang) = pre_vels
                    .iter()
                    .find(|&&(b, _, _)| b == human_handle)
                    .map_or((human_body.linear_velocity, human_body.angular_velocity), |&(_, l, a)| (l, a));
                let lin = if pre_lin.length_squared() > human_body.linear_velocity.length_squared() {
                    pre_lin
                } else {
                    human_body.linear_velocity
                };
                let ang = if pre_ang.length_squared() > human_body.angular_velocity.length_squared() {
                    pre_ang
                } else {
                    human_body.angular_velocity
                };
                if lin.length() >= 0.5 || ang.length() * human_body.reach() >= 0.5 {
                    moving_parts.push((human, human_handle, lin, ang));
                }
            }
        }
        if moving_parts.is_empty() {
            return;
        }
        let (world, objects, cooldowns, time) = (&self.world, &self.objects, &self.glass_cut_cooldown, self.time);
        // Broken glass is a few shards where there's any at all, so what each part could touch is looked for among
        // them, in the order of their bodies as the world's trees would give them, rather than in the trees: that was a
        // look through the whole town for each part of everyone moving, every step, and took 10 to 50 ms a step in
        // `--wreck` with no shard anywhere near
        let mut shards: Vec<(BodyHandle, (Vec3, Vec3))> =
            objects.iter().filter(|(_, o)| is_sharp_glass(o)).filter_map(|(_, o)| Some((o.body?, world.body(o.body?)?.aabb()))).collect();
        if shards.is_empty() {
            return;
        }
        shards.sort_unstable_by_key(|shard| shard.0);
        shards.dedup_by_key(|shard| shard.0);
        let shards = &shards;
        let mut pending: Vec<(usize, ObjectId, BodyHandle, Vec3, Vec3, Vec3, f32)> = through(&moving_parts, 256, |&(human, human_handle, lin, ang)| {
            let human_body = world.body(human_handle).unwrap();
            let (lo, hi) = human_body.aabb();
            let (lo, hi) = (lo - 0.02, hi + 0.02);
            let nearby = shards.iter().filter(move |(_, (min, max))| min.cmple(hi).all() && max.cmpge(lo).all()).map(|shard| shard.0);
            nearby.filter_map(move |glass_handle| {
                let glass_id = ObjectId::from_bits(world.body(glass_handle)?.user_data);
                let glass = objects.get(glass_id).filter(|o| o.body == Some(glass_handle))?;
                if !is_sharp_glass(glass) || cooldowns.iter().any(|&(h, g, until)| h == human && g == glass_id && until > time) {
                    return None;
                }
                let glass_body = world.body(glass_handle)?;
                let (point, inward) = glass_human_contact(glass_body, human_body, 0.015)?;
                let human_v = lin + ang.cross(point - human_body.position);
                let rel_v = glass_body.velocity_at(point) - human_v;
                let v_n = rel_v.dot(inward).max(0.0);
                let v_t = (rel_v - inward * rel_v.dot(inward)).length();
                (v_t >= 0.5 || v_n >= 0.5).then_some((human, glass_id, human_handle, point, inward, rel_v, v_n))
            })
        });
        // the hardest first; the rest are there to be cut on next step, if they still press on it
        pending.sort_by(|a, b| b.5.length_squared().total_cmp(&a.5.length_squared()));
        for (human, glass_id, human_handle, point, inward, rel_v, v_n) in pending {
            self.cut_with_glass(human, glass_id, human_handle, point, inward, rel_v, v_n, 0.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cut_with_glass(&mut self, human: usize, glass_id: ObjectId, human_piece_body: BodyHandle, point: Vec3, inward: Vec3, rel_v: Vec3, v_n: f32, impulse: f32) {
        /// How many cuts can be made in a step. A shop window coming down on somebody is hundreds of shards, each cutting them
        /// again every few steps as they lie in it: 40 ms of one step went on that.
        const MOST: u32 = 2;
        if human >= self.humans.len() || self.on_glass_cut_cooldown(human, glass_id) || self.glass_cuts >= MOST {
            return;
        }
        let (Some(glass_handle), Some(human_body)) = (self.objects.get(glass_id).and_then(|o| o.body), self.world.body(human_piece_body)) else {
            return;
        };
        let Some(glass_body) = self.world.body(glass_handle) else { return };
        let (Shape::Hull(glass_hull), Shape::Hull(human_hull)) = (&glass_body.shape, &human_body.shape) else {
            return;
        };
        let (dist, face_n) = hull_signed_distance(human_hull, human_body.to_local(point));
        let mut point = if dist > 0.0 && dist <= 0.025 { point - (human_body.rotation * face_n) * dist } else { point };
        let piece_k = self.humans[human].flesh.pieces.iter().position(|p| self.objects.get(p.object).and_then(|o| o.body) == Some(human_piece_body));
        // A foot's collision hull includes an invisible HEEL_PAD below y_rest = 0; lift sole contacts to the skin.
        if let Some(k) = piece_k.filter(|&k| matches!(self.humans[human].flesh.pieces[k].segment, 6 | 12)) {
            let fl = &self.humans[human].flesh;
            let rest_y = fl.to_rest(k, human_body, point).y;
            if rest_y < 0.0 {
                point += (human_body.rotation * Vec3::Y) * (-rest_y * fl.scale);
            }
        }
        let v_t_vec = rel_v - inward * rel_v.dot(inward);
        let v_t = v_t_vec.length();
        let m_human = human_body.mass();
        let effective_mass = if glass_body.is_dynamic() {
            let m_glass = glass_body.mass();
            (m_glass * m_human) / (m_glass + m_human)
        } else {
            m_human.min(6.0)
        };
        let force = effective_mass * (v_n * 0.7 + v_t * 1.4) + impulse * (0.35 + 0.6 * v_t.min(4.0));
        if force < 0.15 {
            return;
        }
        let shard_size = (glass_hull.max - glass_hull.min).max_element();
        let depth = (0.003 + 0.004 * force).min(shard_size * 0.7).min(0.06);
        let raw_edge = glass_edge(glass_body, glass_hull, point);
        let mid = (raw_edge[0] + raw_edge[1]) * 0.5;
        let edge = raw_edge.map(|p| p + (point - mid));
        let edge_dir = (edge[1] - edge[0]).normalize_or(Vec3::X);
        let mut sweep_dir = (inward * v_n.max(0.5) + v_t_vec * 0.35).normalize_or(inward);
        if sweep_dir.cross(edge_dir).length_squared() < 0.04 {
            sweep_dir = (sweep_dir - edge_dir * sweep_dir.dot(edge_dir)).normalize_or(edge_dir.any_orthonormal_vector());
        }
        // What they collide with is smoother than they are, and an edge is straighter, so it's brought in from outside
        // to where some of it first meets skin.
        let meets = piece_k.and_then(|k| {
            let (fl, quick) = (&self.humans[human].flesh, &self.humans[human].flesh.template.quick);
            let touches = |along: f32| (0..5).any(|i| quick.depth(fl.to_rest(k, human_body, edge[0].lerp(edge[1], i as f32 * 0.25) + sweep_dir * along)) > 0.0);
            (-25..15).map(|i| i as f32 * 0.002).find(|&along| touches(along))
        });
        let meets = meets.unwrap_or(0.0);
        let start = edge.map(|p| p + sweep_dir * (meets - 0.002));
        let swept_to = edge.map(|p| p + sweep_dir * (meets + depth + 0.002));

        self.glass_cuts += 1;
        let (reach, bone) = flesh::bone_stop(self, human, start, swept_to, force);
        let stopped = [start[0].lerp(swept_to[0], reach), start[1].lerp(swept_to[1], reach)];
        let carves_before = self.humans[human].flesh.carves.len();
        let injuries_before = self.humans[human].injuries.len();
        let piece_cover = piece_k.and_then(|k| self.humans[human].flesh.cover(k)).map_or(0.0, |f| f.cut);
        let pieces = 0..self.humans[human].flesh.pieces.len();
        if let (_, Some(left)) = flesh::cut(self, human, start, stopped, sweep_dir, force, pieces) {
            let on = self.beside_cut(human, start, stopped);
            self.cuts_waiting.push_back(Cut { human, edge: start, stopped, dir: sweep_dir, force, by: None, on, clangs: false, notch: None, left: Some(left) });
        }
        if let Some(at) = bone {
            self.humans[human].flesh.notch(at, force);
        }
        let cut_made = self.humans[human].flesh.carves.len() > carves_before || self.humans[human].injuries.len() > injuries_before;
        if cut_made {
            self.alarm(AlarmKind::Blow(human), None, (stopped[0] + stopped[1]) * 0.5);
            self.gore.spray(point, -sweep_dir, 3, 1.2, 0.7);
            self.gore.splat(point, -sweep_dir, 0.045, v_t_vec);
            self.glass_cut_cooldown.push((human, glass_id, self.time + 0.15));
        } else if force > piece_cover && self.humans[human].flesh.changed {
            self.glass_cut_cooldown.push((human, glass_id, self.time + 0.15));
        }
    }
}

#[cfg(windows)]
impl Context {
    /// Runs `f` on an empty context drawing to a hidden window, for tests of whole scenes outside the
    /// engine. There's one per process, made on first use, since a window's event loop can't be made twice.
    pub fn with_hidden(f: impl FnOnce(&mut Context)) {
        use std::sync::{Mutex, OnceLock};
        use winit::event_loop::EventLoop;
        use winit::platform::windows::EventLoopBuilderExtWindows;

        static CTX: OnceLock<Mutex<Context>> = OnceLock::new();
        let mutex = CTX.get_or_init(|| {
            let event_loop = EventLoop::builder().with_any_thread(true).build().expect("test event loop");
            #[allow(deprecated)]
            let window = Arc::new(event_loop.create_window(Window::default_attributes().with_visible(false)).expect("test window"));
            let ctx = Context::new(window);
            // Keep the Win32 event loop alive without dropping its thread-local state across test threads.
            std::mem::forget(event_loop);
            Mutex::new(ctx)
        });
        let mut ctx = mutex.lock().unwrap_or_else(|e| e.into_inner());
        ctx.clear();
        // nothing left over, so a test goes the same whichever came before it
        ctx.world = World::new();
        ctx.objects = Arena::new();
        ctx.gore = Gore::default();
        ctx.seed = 1;
        ctx.time = 0.0;
        f(&mut ctx);
        ctx.clear();
    }
}

pub(crate) fn is_sharp_glass(object: &Object) -> bool {
    object.material.surface == Surface::Glass && object.crack.is_some()
}

fn hull_signed_distance(hull: &Hull, local_point: Vec3) -> (f32, Vec3) {
    let mut max_d = f32::MIN;
    let mut normal = Vec3::Y;
    for face in &hull.faces {
        let d = face.normal.dot(local_point) - face.offset;
        if d > max_d {
            max_d = d;
            normal = face.normal;
        }
    }
    (max_d, normal)
}

fn glass_human_contact(glass_body: &Body, human_body: &Body, margin: f32) -> Option<(Vec3, Vec3)> {
    let (Shape::Hull(glass_hull), Shape::Hull(human_hull)) = (&glass_body.shape, &human_body.shape) else {
        return None;
    };
    let mut best = (f32::MAX, Vec3::ZERO, Vec3::Y);
    for &v in &glass_hull.vertices {
        let w = glass_body.to_world(v);
        let (d, n) = hull_signed_distance(human_hull, human_body.to_local(w));
        if d < best.0 {
            let inward = human_body.rotation * (-n);
            best = (d, w + inward * d.max(0.0), inward);
        }
    }
    if best.0 > margin {
        for &v in &human_hull.vertices {
            let w = human_body.to_world(v);
            let (d, n) = hull_signed_distance(glass_hull, glass_body.to_local(w));
            if d < best.0 {
                best = (d, w, glass_body.rotation * n);
            }
        }
    }
    (best.0 <= margin).then_some((best.1, best.2))
}

fn glass_edge(body: &Body, hull: &Hull, point: Vec3) -> [Vec3; 2] {
    let local = body.to_local(point);
    let mut best_fracture: Option<(f32, Vec3, Vec3)> = None;
    let mut best_fallback: Option<(f32, Vec3, Vec3)> = None;
    for edge in &hull.edges {
        let f0 = &hull.faces[edge.faces[0] as usize];
        let f1 = &hull.faces[edge.faces[1] as usize];
        let (a, b) = (hull.vertices[edge.a as usize], hull.vertices[edge.b as usize]);
        let ab = b - a;
        let len_sq = ab.length_squared();
        let t = if len_sq > 1e-10 { ((local - a).dot(ab) / len_sq).clamp(0.0, 1.0) } else { 0.0 };
        let dist = local.distance(a + ab * t);
        if f0.interior || f1.interior {
            // Prefer a full fracture rim over a 6 mm thickness edge when both meet near `point`.
            let score = dist - if len_sq >= 0.012 * 0.012 { 0.004 } else { 0.0 };
            if best_fracture.is_none_or(|b| score < b.0) {
                best_fracture = Some((score, a, b));
            }
        } else {
            let score = dist + f0.normal.dot(f1.normal).max(0.0) * 0.02;
            if best_fallback.is_none_or(|b| score < b.0) {
                best_fallback = Some((score, a, b));
            }
        }
    }
    let Some((_, a, b)) = best_fracture.or(best_fallback) else {
        let dir = body.rotation * Vec3::X;
        return [point - dir * 0.015, point + dir * 0.015];
    };
    let (wa, wb) = (body.to_world(a), body.to_world(b));
    let ab = wb - wa;
    let len = ab.length();
    let dir = if len > 1e-6 { ab / len } else { body.rotation * Vec3::X };
    let s = if len > 1e-6 { (point - wa).dot(dir).clamp(0.0, len) } else { 0.0 };
    if len <= 0.015 {
        let mid = wa + dir * s;
        [mid - dir * 0.0075, mid + dir * 0.0075]
    } else if len <= 0.14 {
        [wa, wb]
    } else {
        let center = s.clamp(0.07, len - 0.07);
        [wa + dir * (center - 0.07), wa + dir * (center + 0.07)]
    }
}

/// Faces of fragment `i` that lie against a fragment it's still joined to. They're inside whole
/// material, so they shouldn't be drawn.
fn faces_against_joined(world: &World, fragments: &[Fragment], joins: &[(usize, usize)], i: usize) -> Vec<usize> {
    if !world.has_joints(fragments[i].body) {
        return Vec::new();
    }
    let planes = |body: &Body| -> Vec<(Vec3, f32, bool)> {
        let Shape::Hull(hull) = &body.shape else { return Vec::new() };
        hull.faces
            .iter()
            .map(|f| {
                let normal = body.rotation * f.normal;
                (normal, f.offset + normal.dot(body.position), f.interior)
            })
            .collect()
    };
    let Some(body) = world.body(fragments[i].body) else { return Vec::new() };
    let own = planes(body);
    let mut hidden = Vec::new();
    for &(a, b) in joins {
        let other = match (a == i, b == i) {
            (true, _) => b,
            (_, true) => a,
            _ => continue,
        };
        if !world.has_joints(fragments[other].body) {
            continue;
        }
        let Some(other) = world.body(fragments[other].body) else { continue };
        for (normal, offset, _) in planes(other) {
            // the same plane seen from the other side
            let facing = own.iter().position(|&(n, d, interior)| interior && n.dot(normal) < -0.999 && (d + offset).abs() < 1e-4);
            if let Some(f) = facing {
                hidden.push(f);
            }
        }
    }
    hidden
}

fn q(x: f32) -> i32 {
    (x * 10_000.0).round() as i32
}

fn q3(v: Vec3) -> [i32; 3] {
    [q(v.x), q(v.y), q(v.z)]
}

fn mat_bits(m: Material) -> (u32, u32, u32, u32, u32, u8) {
    (m.color.x.to_bits(), m.color.y.to_bits(), m.color.z.to_bits(), m.roughness.to_bits(), m.metallic.to_bits(), m.surface as u8)
}

fn hash_key<T: Hash>(v: &T) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

fn is_axis_box(hull: &Hull) -> bool {
    hull.vertices.len() == 8 && hull.faces.len() == 6 && hull.faces.iter().all(|f| f.normal.abs().max_element() > 0.999)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn a_blast_scales_with_distance_over_the_cube_root_of_the_charge() {
        // side-on 247 kPa at 2 m/kg^(1/3) and 31 kPa at 5, as the Kingery-Bulmash curves give,
        // reflected to about 3.5 and 2.3 times that off a wall facing it
        let (near, near_impulse) = blast_wave(2.0, 1.0).unwrap();
        let (far, far_impulse) = blast_wave(5.0, 1.0).unwrap();
        assert!((near - 877.0).abs() < 10.0 && (far - 70.0).abs() < 2.0, "{near} and {far} kPa");
        assert!(near_impulse > far_impulse * 3.0, "{near_impulse} and {far_impulse} Pa·s");
        // eight times the charge is the same blast twice as far off
        assert!((blast_wave(4.0, 8.0).unwrap().0 - near).abs() < 1.0);
        assert!(blast_wave(11.0, 1.0).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn masonry_damage_opens_a_crack_before_overmatch_breaks_it() {
        with_test_context(|ctx| {
            let body = Body::new_dynamic(Shape::cuboid(Vec3::new(0.1075, 0.0325, 0.05125)), 1900.0).with_position(Vec3::Y);
            let id = ctx.spawn_destructible(body, Material::BRICK, Destructible::brick());
            let point = Vec3::new(0.0, 1.0, 0.05125);
            let toughness = ctx.objects.get(id).unwrap().destructible.unwrap().toughness;
            assert!(!ctx.damage(id, point, Vec3::NEG_Z, toughness * 0.5));
            assert!(ctx.objects.get(id).is_some(), "a light hit should leave the unit whole");
            assert!(ctx.damage(id, point, Vec3::NEG_Z, toughness * 1.2));
            assert!(ctx.objects.get(id).is_none(), "a cracked unit should have split faces");
            assert!(ctx.world.bodies().count() > 1, "the crack made no fragments");
        });
    }

    #[cfg(windows)]
    pub(crate) fn with_test_context(f: impl FnOnce(&mut Context)) {
        Context::with_hidden(f);
    }

    #[cfg(windows)]
    #[test]
    fn approval_test_ball_crazes_laminated_glass_without_tearing_through() {
        with_test_context(|ctx| {
            let pane = Body::new_static(Shape::cuboid(Vec3::new(0.5, 0.5, 0.003)))
                .with_position(Vec3::new(0.0, 1.5, 0.0))
                .with_density(2500.0);
            let pane_id = ctx.spawn_destructible(pane, Material::GLASS, Destructible::laminated_glass());
            let speed = (2.0 * 9.81 * 4.0f32).sqrt();
            let momentum = 2.26 * speed;

            assert!(ctx.break_glass(pane_id, Vec3::new(0.0, 1.5, 0.003), Vec3::NEG_Z, momentum, Some(speed), 0.0));
            assert!(ctx.objects.get(pane_id).is_some(), "the pane should stay in its frame");
            assert!(ctx.objects.get(pane_id).unwrap().cracked.is_some(), "the pane should be crazed");
        });
    }

    /// Runs a steel ball of `radius` and a windscreen in a 1.2 t car into each other, and returns the
    /// ball's speed afterwards, the car's, and whether the pane's still whole.
    #[cfg(windows)]
    fn ball_meets_windscreen(ctx: &mut Context, radius: f32, ball: f32, car: f32) -> (f32, f32, bool) {
        let gravity = std::mem::take(&mut ctx.world.gravity);
        let part = |half: Vec3, density: f32, at: Vec3| {
            let mut body = Body::new_dynamic(Shape::cuboid(half), density).with_position(at).with_velocity(Vec3::Z * car);
            body.collision_group = 77;
            body
        };
        let pane = ctx.spawn_destructible(part(Vec3::new(0.6, 0.4, 0.003), 2500.0, Vec3::Y * 50.0), Material::GLASS, Destructible::laminated_glass());
        let pane_body = ctx.objects.get(pane).unwrap().body.unwrap();
        // the frame, all round it, for something to go through
        for (at, half) in [(Vec3::X * 0.75, Vec3::new(0.1, 0.5, 0.4)), (Vec3::X * -0.75, Vec3::new(0.1, 0.5, 0.4))] {
            let frame = ctx.spawn(part(half, 3750.0, Vec3::Y * 50.0 + at), Material::STEEL);
            let frame = ctx.objects.get(frame).unwrap().body.unwrap();
            ctx.world.add_joint(frame, pane_body, glengine_physics::JointDesc::weld(Vec3::Y * 50.0 + at * 0.8));
        }
        let shot = Body::new_dynamic(Shape::sphere(radius), 7800.0).with_position(Vec3::new(0.0, 50.0, 1.0)).with_velocity(Vec3::Z * ball);
        let shot = ctx.spawn(shot, Material::STEEL);
        let shot = ctx.objects.get(shot).unwrap().body.unwrap();
        for _ in 0..30 {
            ctx.step_physics(1.0 / 60.0);
        }
        ctx.world.gravity = gravity;
        let (mut momentum, mut mass) = (0.0, 0.0);
        for (_, body) in ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && b.collision_group == 77 && b.mass() > 100.0) {
            momentum += body.mass() * body.linear_velocity.z;
            mass += body.mass();
        }
        (ctx.world.body(shot).unwrap().linear_velocity.z, momentum / mass, ctx.objects.get(pane).is_some())
    }

    #[cfg(windows)]
    #[test]
    fn a_heavy_ball_goes_through_a_windscreen_whichever_of_them_moves() {
        with_test_context(|ctx| {
            let (ball, car, whole) = ball_meets_windscreen(ctx, 0.18, -10.0, 0.0);
            assert!(!whole && ball < -8.5 && car.abs() < 0.4, "ball {ball} m/s, car {car} m/s, pane whole: {whole}");
        });
        with_test_context(|ctx| {
            let (ball, car, whole) = ball_meets_windscreen(ctx, 0.18, 0.0, 10.0);
            assert!(!whole && ball.abs() < 1.5 && car > 9.6, "ball {ball} m/s, car {car} m/s, pane whole: {whole}");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_heavy_ball_gets_back_what_a_fixed_windscreen_took_off_it() {
        with_test_context(|ctx| {
            let pane = Body::new_static(Shape::cuboid(Vec3::new(0.6, 0.4, 0.003))).with_position(Vec3::Y * 50.0).with_density(2500.0);
            let pane = ctx.spawn_destructible(pane, Material::GLASS, Destructible::laminated_glass());
            let shot = Body::new_dynamic(Shape::sphere(0.18), 7800.0).with_position(Vec3::new(0.0, 50.0, 0.6)).with_velocity(Vec3::NEG_Z * 10.0);
            let shot = ctx.spawn(shot, Material::STEEL);
            let shot = ctx.objects.get(shot).unwrap().body.unwrap();
            for _ in 0..20 {
                ctx.step_physics(1.0 / 60.0);
            }
            let speed = ctx.world.body(shot).unwrap().linear_velocity.z;
            // 250 J of 9.5 kJ is an eightieth of its speed
            assert!(ctx.objects.get(pane).is_none() && (-10.1..-9.0).contains(&speed), "going {speed} m/s");
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_light_ball_is_stopped_by_a_windscreen() {
        // 2.26 kg at 8.9 m/s, as dropped 4 m to approve one
        with_test_context(|ctx| {
            let (ball, _, whole) = ball_meets_windscreen(ctx, 0.041, -8.9, 0.0);
            assert!(whole && ball > -1.0, "ball {ball} m/s, pane whole: {whole}");
        });
    }

    #[cfg(windows)]
    #[test]
    fn glass_breaks_progressively_into_smaller_transparent_shards() {
        with_test_context(|ctx| {
            ctx.seed = 42;
            let pane = Body::new_static(Shape::cuboid(Vec3::new(0.5, 0.5, 0.003)))
                .with_position(Vec3::new(0.0, 1.5, 0.0))
                .with_density(2500.0);
            let pane_id = ctx.spawn_destructible(pane, Material::GLASS, Destructible::glass());
            assert!(ctx.break_glass(pane_id, Vec3::new(0.0, 1.5, 0.003), Vec3::NEG_Z, 12.0, Some(20.0), 0.0));

            let glass_shards = |ctx: &Context| -> Vec<(ObjectId, f32)> {
                ctx.objects
                    .iter()
                    .filter(|(_, o)| o.material.surface == Surface::Glass && o.crack.is_some())
                    .filter_map(|(id, o)| {
                        let b = ctx.world.body(o.body?)?;
                        let Shape::Hull(h) = &b.shape else { return None };
                        Some((id, h.volume()))
                    })
                    .collect()
            };

            let gen1 = glass_shards(ctx);
            assert!(gen1.len() >= 10, "expected many shards from pane, got {}", gen1.len());
            assert!(gen1.iter().any(|&(id, _)| ctx.objects.get(id).unwrap().destructible.is_some_and(|d| d.is_glass())));

            // Break a medium gen-1 shard a 2nd time (choose one between 0.08 m and 0.25 m across if available)
            let &(shard1, vol1) = gen1
                .iter()
                .filter(|&&(id, v)| ctx.objects.get(id).unwrap().destructible.is_some_and(|d| d.is_glass()) && v > 1.5e-5)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            let pos1 = ctx.world.body(ctx.objects.get(shard1).unwrap().body.unwrap()).unwrap().position;
            let rubble_before = ctx.rubble.len();
            assert!(ctx.break_glass(shard1, pos1, Vec3::NEG_Y, 1.5, Some(8.0), 0.0));
            assert_eq!(ctx.rubble.len(), rubble_before, "2nd break should not dump glass into opaque rubble");

            let gen2: Vec<_> = glass_shards(ctx).into_iter().filter(|&(id, v)| id != shard1 && v < vol1).collect();
            assert!(gen2.len() >= 2, "expected progressive sub-shards on 2nd break, got {}", gen2.len());
            let &(shard2, vol2) = gen2
                .iter()
                .filter(|&&(id, v)| ctx.objects.get(id).unwrap().destructible.is_some_and(|d| d.is_glass()) && v > 2e-6)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            let pos2 = ctx.world.body(ctx.objects.get(shard2).unwrap().body.unwrap()).unwrap().position;
            assert!(ctx.break_glass(shard2, pos2, Vec3::NEG_Y, 0.5, Some(5.0), 0.0));
            assert_eq!(ctx.rubble.len(), rubble_before, "3rd break should still produce real glass shards, not rubble");

            let gen3: Vec<_> = glass_shards(ctx).into_iter().filter(|&(id, v)| id != shard2 && v < vol2).collect();
            assert!(!gen3.is_empty(), "expected smaller transparent glass shards on 3rd break");
        });
    }

    /// Glass keeps breaking by its size: dropped 30 cm onto concrete on an edge, at 2.4 m/s, shards 30 cm across
    /// break and ones 2 cm across hardly ever do, where nine of twelve of those broke when every shard broke at
    /// 2.2 m/s whatever its size. One that's come to rest still breaks when a brick lands on it.
    #[cfg(windows)]
    #[test]
    fn glass_shards_break_again_by_their_size() {
        with_test_context(|ctx| {
            ctx.seed = 42;
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let broken = |ctx: &mut Context, across: f32| {
                let ids: Vec<ObjectId> = (0..12)
                    .map(|i| {
                        let shape = Shape::cuboid(Vec3::new(across * 0.5, across * 0.5, 0.003));
                        let Shape::Hull(hull) = &shape else { unreachable!() };
                        let toughness = shard_toughness(2500.0 * across * across * 0.006, hull);
                        let at = Vec3::new(i as f32 * 0.8 - 4.4, 0.3 + across, 0.0);
                        let shard = Body::new_dynamic(shape, 2500.0).with_position(at).with_rotation(Quat::from_rotation_x(1.2));
                        let id = ctx.spawn_destructible(shard, Material::GLASS, Destructible { toughness, ..Destructible::glass() });
                        ctx.objects.get_mut(id).unwrap().crack = Some((at, 0.0));
                        id
                    })
                    .collect();
                for _ in 0..60 {
                    ctx.time += 1.0 / 60.0;
                    ctx.step_physics(1.0 / 60.0);
                }
                let broken = ids.iter().filter(|&&id| ctx.objects.get(id).is_none()).count();
                for id in ctx.objects.iter().filter(|(_, o)| o.material.surface == Surface::Glass).map(|(id, _)| id).collect::<Vec<_>>() {
                    ctx.despawn(id);
                }
                broken
            };
            let (big, small) = (broken(ctx, 0.3), broken(ctx, 0.02));
            println!("dropped 30 cm on an edge: {big} of 12 shards 30 cm across broke, {small} of 12 2 cm across");
            assert!(big >= 10 && small <= 3, "{big} of the big shards broke and {small} of the small ones");

            let across = 0.05;
            let shape = Shape::cuboid(Vec3::new(across * 0.5, 0.003, across * 0.5));
            let Shape::Hull(hull) = &shape else { unreachable!() };
            let toughness = shard_toughness(2500.0 * across * across * 0.006, hull);
            let lying = Body::new_dynamic(shape, 2500.0).with_position(Vec3::new(0.0, 0.004, 0.0));
            let shard = ctx.spawn_destructible(lying, Material::GLASS, Destructible { toughness, ..Destructible::glass() });
            ctx.objects.get_mut(shard).unwrap().crack = Some((Vec3::ZERO, 0.0));
            ctx.grit_pending.push(shard);
            for _ in 0..120 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            assert!(ctx.objects.get(shard).is_some(), "the shard broke lying still");
            let brick = Body::new_dynamic(Shape::cuboid(Vec3::new(0.1, 0.05, 0.035)), 1800.0).with_position(Vec3::Y * 0.3).with_velocity(Vec3::NEG_Y * 3.0);
            ctx.spawn(brick, Material::BRICK);
            for _ in 0..30 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            assert!(ctx.objects.get(shard).is_none(), "a brick landed on a shard and it stayed whole");
        });
    }

    /// Sheet steel welded at its ends takes a dent whole, and pushed in at the middle until it tears, parts along the
    /// tear once that has run across enough of it (`TEARS_THROUGH`), where it used to stay one piece with a hole drawn in
    /// it. Each part still hangs on its own end and keeps what was dented of it, and dents on.
    #[cfg(windows)]
    #[test]
    fn a_torn_sheet_parts_along_the_tear_and_bends_on() {
        with_test_context(|ctx| {
            ctx.seed = 7;
            let posts = [-0.55, 0.55].map(|x| ctx.world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.05))).with_position(Vec3::new(x, 1.0, 0.0))));
            let sheet = Body::new_dynamic(Shape::cuboid(Vec3::new(0.5, 0.004, 0.2)), 7850.0).with_position(Vec3::Y);
            let panel = ctx.spawn_destructible(sheet, Material::STEEL, Destructible::sheet_steel());
            let handle = ctx.objects.get(panel).unwrap().body.unwrap();
            for (post, x) in posts.into_iter().zip([-0.5, 0.5]) {
                ctx.world.add_joint(post, handle, glengine_physics::JointDesc::weld(Vec3::new(x, 1.0, 0.0)));
            }
            let top = Vec3::new(0.0, 1.004, 0.0);
            ctx.dent(panel, top, Vec3::NEG_Y, 0.03, 0.0);
            assert!(ctx.objects.get(panel).is_some(), "a shallow dent parted it");
            let mut pushes = 0;
            while ctx.objects.get(panel).is_some() && pushes < 12 {
                ctx.dent(panel, top + Vec3::NEG_Y * (0.03 + 0.06 * pushes as f32), Vec3::NEG_Y, 0.06, 0.0);
                pushes += 1;
            }
            let steel: Vec<ObjectId> = ctx.objects.iter().filter(|(_, o)| o.dent.is_some()).map(|(id, _)| id).collect();
            println!("parted after {pushes} pushes of 6 cm into {} pieces", steel.len());
            assert_eq!(steel.len(), 2, "it didn't part in two");
            for &part in &steel {
                let body = ctx.objects.get(part).unwrap().body.unwrap();
                assert!(ctx.world.has_joints(body), "a part of it came off its end");
                let hit = ctx.world.body(body).unwrap().position + Vec3::Y * 0.01;
                let before = ctx.objects.get(part).unwrap().dent.as_ref().unwrap().mesh.vertices.iter().map(|v| v.position[1]).fold(f32::MAX, f32::min);
                ctx.dent(part, hit, Vec3::NEG_Y, 0.02, 0.0);
                let after = ctx.objects.get(part).unwrap().dent.as_ref().unwrap().mesh.vertices.iter().map(|v| v.position[1]).fold(f32::MAX, f32::min);
                assert!(after < before - 0.005 || after < -0.05, "a part of it didn't dent: {before} to {after}");
            }
        });
    }

    #[cfg(windows)]
    #[test]
    fn settled_glass_shards_stay_destructible_and_tempered_clumps_subdivide() {
        with_test_context(|ctx| {
            ctx.seed = 42;
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            // Break an annealed pane above the ground and let shards settle
            let pane = Body::new_static(Shape::cuboid(Vec3::new(0.25, 0.25, 0.003)))
                .with_position(Vec3::new(0.0, 0.3, 0.0))
                .with_density(2500.0);
            let pane_id = ctx.spawn_destructible(pane, Material::GLASS, Destructible::glass());
            assert!(ctx.break_glass(pane_id, Vec3::new(0.0, 0.3, 0.003), Vec3::NEG_Z, 8.0, Some(15.0), 0.0));

            let dt = 1.0 / 60.0;
            for _ in 0..360 {
                ctx.time += dt;
                ctx.step_physics(dt);
                if !ctx.grit_settled.is_empty() {
                    break;
                }
            }
            assert!(!ctx.grit_settled.is_empty(), "expected glass shards to settle into grit_settled");
            for &id in &ctx.grit_settled {
                if let Some(obj) = ctx.objects.get(id) {
                    if obj.material.surface == Surface::Glass {
                        assert!(obj.destructible.is_some_and(|d| d.is_glass()), "settled glass shard lost destructible");
                    }
                }
            }

            // Tempered glass clump > 5.5 cm should dice into smaller clumps before turning into rubble
            ctx.clear();
            let clump = Body::new_dynamic(Shape::cuboid(Vec3::new(0.075, 0.075, 0.003)), 2500.0).with_position(Vec3::new(0.0, 1.0, 0.0));
            let clump_id = ctx.spawn_destructible(clump, Material::GLASS, Destructible::tempered_glass());
            ctx.objects.get_mut(clump_id).unwrap().crack = Some((Vec3::new(0.0, 1.0, 0.0), 0.0));
            let rubble_before = ctx.rubble.len();
            assert!(ctx.break_glass(clump_id, Vec3::new(0.0, 1.0, 0.003), Vec3::NEG_Y, 4.0, Some(6.0), 0.0));
            assert_eq!(ctx.rubble.len(), rubble_before, "15 cm tempered clump should subdivide into smaller clumps first");
            let sub_clumps = ctx.objects.iter().filter(|(_, o)| o.material.surface == Surface::Glass && o.destructible.is_some()).count();
            assert!(sub_clumps >= 2, "expected smaller tempered clumps, got {sub_clumps}");
        });
    }

    #[cfg(windows)]
    #[test]
    fn sharp_glass_cuts_bare_flesh_and_shoes_resist_light_step() {
        use crate::cloth::SHOES;
        use crate::human::{dress, spawn_human};

        with_test_context(|ctx| {
            ctx.seed = 42;
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let head_id = ctx.humans[h].parts[3];
            let head_pos = ctx.world.body(ctx.objects.get(head_id).unwrap().body.unwrap()).unwrap().position;

            // Create a real sharp broken glass shard (~0.10 kg) and throw it into the bare face/neck
            let shard_src = Body::new_dynamic(Shape::cuboid(Vec3::new(0.08, 0.08, 0.003)), 2500.0)
                .with_position(head_pos + Vec3::Z * 0.25)
                .with_density(2500.0);
            let src_id = ctx.spawn_destructible(shard_src, Material::GLASS, Destructible::glass());
            assert!(ctx.break_glass(src_id, head_pos + Vec3::Z * 0.25, Vec3::NEG_Z, 2.0, Some(6.0), 0.0));
            let shard_body = ctx
                .objects
                .iter()
                .filter(|(_, o)| o.material.surface == Surface::Glass && o.crack.is_some())
                .filter_map(|(_, o)| o.body)
                .max_by(|&a, &b| ctx.world.body(a).unwrap().mass().total_cmp(&ctx.world.body(b).unwrap().mass()))
                .unwrap();
            {
                let b = ctx.world.body_mut(shard_body).unwrap();
                b.position = head_pos + Vec3::Z * 0.14;
                b.linear_velocity = Vec3::NEG_Z * 8.0;
            }
            let dt = 1.0 / 60.0;
            for _ in 0..8 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            assert!(!ctx.humans[h].flesh.carves.is_empty(), "fast broken glass shard should cut bare head/neck");
            assert!(!ctx.humans[h].injuries.is_empty() || !ctx.humans[h].flesh.wells.is_empty(), "cut should injure or bleed");

            // Now test leather shoes resisting a light step on a small settled shard
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h2 = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            dress(ctx, h2, &[SHOES]);
            let r_foot_id = ctx.humans[h2].parts[12];
            let r_foot_body = ctx.objects.get(r_foot_id).unwrap().body.unwrap();
            let foot_pos = ctx.world.body(r_foot_body).unwrap().position;

            // Small settled static sharp shard lying on the ground under the ball of the shoed right foot
            let small_shard = Body::new_static(Shape::cuboid(Vec3::new(0.025, 0.003, 0.025)))
                .with_position(Vec3::new(foot_pos.x, 0.003, foot_pos.z + 0.075))
                .with_density(2500.0);
            let small_id = ctx.spawn_destructible(small_shard, Material::GLASS, Destructible::glass());
            ctx.objects.get_mut(small_id).unwrap().crack = Some((foot_pos, 0.0));

            let foot = ctx.world.body_mut(r_foot_body).unwrap();
            foot.linear_velocity = Vec3::new(0.0, -0.5, 0.6);
            foot.wake();
            for _ in 0..5 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            assert!(
                !ctx.humans[h2].flesh.carves.iter().any(|c| c.segment == 12),
                "leather shoes should resist a light step on a small glass shard"
            );

            // Bare foot taking the exact same light step on a settled shard gets cut
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h3 = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let r_foot3_body = ctx.objects.get(ctx.humans[h3].parts[12]).unwrap().body.unwrap();
            let foot3_pos = ctx.world.body(r_foot3_body).unwrap().position;
            let bare_shard = Body::new_static(Shape::cuboid(Vec3::new(0.025, 0.003, 0.025)))
                .with_position(Vec3::new(foot3_pos.x, 0.003, foot3_pos.z + 0.075))
                .with_density(2500.0);
            let bare_id = ctx.spawn_destructible(bare_shard, Material::GLASS, Destructible::glass());
            ctx.objects.get_mut(bare_id).unwrap().crack = Some((foot3_pos, 0.0));
            let foot3 = ctx.world.body_mut(r_foot3_body).unwrap();
            foot3.linear_velocity = Vec3::new(0.0, -0.5, 0.6);
            foot3.wake();
            for _ in 0..5 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            assert!(
                ctx.humans[h3].flesh.carves.iter().any(|c| c.segment == 12),
                "bare foot stepping/sliding across settled glass shard should be cut"
            );
        });
    }
}
