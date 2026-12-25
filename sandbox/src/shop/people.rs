//! Who's in the shop: customers who come in from the mall, go round with a trolley, queue, pay and go home, the staff, and what
//! they all do when somebody starts something. Everyone's a puppet till they're hurt (see `glengine::Puppet`).

use super::plan::{self, BAY, TILLS, TILL_X, WAY_IN};
use super::trolley::{self, Trolley};
use glengine::glam::{Quat, Vec2, Vec3, Vec4};
use glengine::physics::Rng;
use glengine::render::Ui;
use glengine::*;
use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;

const CUSTOMERS: usize = 46;
const FILLERS: usize = 8;
/// How many of the customers are on their way in along the mall to begin with.
const ARRIVING: usize = 7;
/// The tills that are open: every other one, with somebody on it.
const OPEN: [usize; 6] = [0, 2, 4, 6, 8, 10];
/// Where customers come from and go to: just inside the pavilion's doors.
const HOME: Vec3 = Vec3::new(69.2, 0.0, -15.6);
/// How long after they know something's happened they ring about it, s at least and at most: once they're away from it.
const RINGS: [f32; 2] = [4.0, 10.0];
/// How long the police and the guard look about where they've been told to come before they give it up, s.
const LOOKS_ROUND: f32 = 45.0;
/// With nothing more happening for this long they come back in, s.
const CALMS: f32 = 75.0;
/// The police come this long after it's plain they're needed, s, and in twos this far apart, up to so many at once.
const ANSWERS: f32 = 80.0;
const BETWEEN: f32 = 24.0;
const MOST_POLICE: usize = 8;
/// How many ways are worked out in a frame: the rest are asked for again in the next.
const WAYS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Job {
    Shopping,
    Till(usize),
    Filling,
    Desk,
    Guard,
    Police,
    Sitting,
    Cafe,
    Cobbler,
    Baker,
}

/// Where someone's going, and so what they do when they get there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stop {
    /// A shelf, that way from where they'll stand.
    Shelf(Vec3),
    Till(usize),
    Checkout(usize),
    Post,
    /// Somewhere there was a noise, or something's been found, to see what it is.
    See(Vec3),
    Home,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    Walking(Stop),
    Looking { until: f32, next: f32, facing: Vec3 },
    Queueing(usize),
    Paying { until: f32, facing: Vec3 },
    AtWork,
    Frozen(f32),
    Running,
    Cowering,
    Away(f32),
}

struct Someone {
    id: Option<PuppetId>,
    /// What moves them once they've been woken.
    folk: Option<Folk>,
    job: Job,
    doing: Doing,
    way: VecDeque<Vec3>,
    /// How many more things they've come for.
    list: usize,
    pace: f32,
    /// 0 for someone who goes to pieces to 1 for someone who keeps their head.
    nerve: f32,
    trolley: Option<Trolley>,
    /// When it'll have sunk in that something's wrong, and where that is.
    fright: Option<(f32, Vec3)>,
    /// Where they were and when, to know when they've got nowhere.
    since: (Vec3, f32),
    /// Until then they walk past everyone regardless, having stood face to face with somebody for long enough.
    pushes: f32,
    /// When they can next ask the way, there having been none.
    asks: f32,
}

pub struct People {
    ground: Ground,
    all: Vec<Someone>,
    /// Who's waiting at each till, first the one paying.
    queues: Vec<Vec<usize>>,
    checkouts: Vec<Option<usize>>,
    /// The chairs that are taken in the cafe, and the way each faces.
    seats: Vec<(Vec3, Vec3)>,
    /// Where to stand at each bay, and which way it is from there.
    shelves: Vec<(Vec3, Vec3)>,
    rng: Rng,
    learnt: u64,
    /// Who's about to ring and when, about what where, and how much worse things are for it.
    calls: Vec<(f32, usize, Vec3, f32)>,
    /// Where the last who rang said to come, and when anybody got there.
    scene: Option<Vec3>,
    reached: Option<f32>,
    /// What somebody's just come out with, and until when it's shown.
    said: Option<(&'static str, f32)>,
    /// When something last happened, and when it was first bad enough for the police.
    last: f32,
    called: Option<f32>,
    sent: f32,
    /// Police who've been sent and aren't there yet: their uniforms are cut and their bodies made while the game goes on.
    coming: Vec<PuppetId>,
    /// How bad things have got: nought on an ordinary day, and the police are called at 1.
    heat: f32,
    /// Whether the police come at all.
    pub law: bool,
    spread: f32,
    asked: usize,
    frame: u32,
}

/// What everyone does with themselves for a frame.
#[derive(Default)]
struct Moves {
    walk: Vec3,
    face: Option<Vec3>,
    look: Option<Vec3>,
    hands: [Option<Hold>; 2],
    crouch: f32,
    lean: f32,
    seat: Option<Seat>,
}

fn dye(hex: u32) -> Vec3 {
    let part = |shift: u32| (((hex >> shift) & 255) as f32 / 255.0).powf(2.2);
    Vec3::new(part(16), part(8), part(0))
}

fn pick<T: Copy>(rng: &mut Rng, from: &[T]) -> T {
    from[(rng.next_u64() % from.len() as u64) as usize]
}

/// Who they are and what they've got on: a few builds and outfits between them, since each has its own shapes to work out, in all
/// sorts of colours. It's December, so whoever's come in from outside is in a coat, a fleece or something knitted.
fn person(rng: &mut Rng, job: Job) -> Person {
    const COATS: [u32; 20] = [
        0x17181c, 0x17181c, 0x17181c, 0x20242c, 0x1d2740, 0x22304e, 0x5b2230, 0x3c4232, 0x2f4436, 0x6e6a5e, 0x8a7a5c, 0x4c4c55, 0x274b5e, 0x8a4a1e, 0xb7b0a0, 0x9c2a2a,
        0xb98a2c, 0x7f8a92, 0x2f6b6a, 0xa86a78,
    ];
    const WOOLS: [u32; 9] = [0x17181c, 0x1d2233, 0x3a3b40, 0x5a5a5e, 0x8a7350, 0x6b5138, 0x4a2430, 0xb09468, 0x7a2a30];
    const KNITS: [u32; 15] = [0x20242c, 0x3b4a63, 0x5b2230, 0x2f4436, 0x8c3b34, 0x9a8a6c, 0xcfc8b8, 0x4c4c55, 0x7b5a78, 0xa9762e, 0x6f7f8c, 0xb8848a, 0xa32c30, 0x3f6f6a, 0xd6d2c6];
    const HATS: [u32; 11] = [0x17181c, 0x17181c, 0x3a3b40, 0x1d2740, 0x5b2230, 0xa9762e, 0x2f4436, 0xcfc8b8, 0x274b5e, 0x9c2a2a, 0x7f8a92];
    const HOODS: [u32; 9] = [0x77787c, 0x77787c, 0x1a1a1d, 0x1a1a1d, 0x1d2740, 0x5b2230, 0x33483a, 0x4c4c55, 0x9a8a6c];
    const DENIMS: [u32; 7] = [0x22304e, 0x2b3a5c, 0x2b3a5c, 0x4a5f82, 0x6b7f9c, 0x1b1c22, 0x3a3c42];
    const TROUSERS: [u32; 6] = [0x26272c, 0x35373d, 0x4a4438, 0x8a7a5c, 0x1d2740, 0x5b5346];
    const TRAINERS: [u32; 7] = [0xe0ddd6, 0xe0ddd6, 0x15151a, 0x15151a, 0x5c6470, 0x22304e, 0x8a8a8c];
    const LEATHERS: [u32; 5] = [0x15151a, 0x15151a, 0x3a2618, 0x5a3a22, 0x6b4a2c];
    const SHIRTS: [u32; 6] = [0xe8e8e4, 0x9db4cf, 0x9db4cf, 0xc9a8a8, 0x3b4a63, 0x6f7f8c];
    const BLACK: u32 = 0x16161a;
    const WHITE: u32 = 0xe8e8e4;
    // Tesco's blue
    const BLUE: u32 = 0x0a3fa8;
    use {Cut::*, Fit::*};
    let shopping = matches!(job, Job::Shopping | Job::Sitting);
    let woman = rng.f32() < 0.52;
    // half of the grown people here are over a body mass index of 27 or so, and a few are slight (Health Survey for England 2022)
    let (slim, fuller, stout) = (Build { fat: 0, muscle: 1, ..Build::FIT_MAN }, Build { fat: 2, muscle: 1, ..Build::FIT_MAN }, Build { fat: 3, muscle: 1, ..Build::FIT_MAN });
    let build = match (woman, rng.f32()) {
        (true, _) if job == Job::Police => Build::WOMAN,
        (false, _) if job == Job::Police => Build::FIT_MAN,
        (true, roll) if roll < 0.1 => Build { fat: 0, ..Build::WOMAN },
        (true, roll) if roll < 0.46 => Build::WOMAN,
        (true, roll) if roll < 0.75 => Build { fat: 2, ..Build::WOMAN },
        (true, _) => Build { fat: 3, ..Build::WOMAN },
        (false, roll) if roll < 0.1 => slim,
        (false, roll) if roll < 0.42 => Build::FIT_MAN,
        (false, roll) if roll < 0.75 => fuller,
        _ => stout,
    };
    // most people are about the middle of it
    let height = if woman { 1.52 + 0.11 * (rng.f32() + rng.f32()) } else { 1.65 + 0.12 * (rng.f32() + rng.f32()) };
    let age = match job {
        Job::Police => rng.range(24.0, 45.0),
        _ if shopping => 19.0 + 60.0 * rng.f32().powf(1.3),
        _ => rng.range(19.0, 64.0),
    };
    let feet = if shopping {
        let roll = rng.f32();
        if roll < if age > 60.0 { 0.75 } else { 0.12 } {
            vec![(Shoes, pick(rng, &LEATHERS), Close), (Trousers, pick(rng, &TROUSERS), Fitted)]
        } else if woman && roll > 0.88 {
            vec![(Boots, pick(rng, &LEATHERS), Close), (Leggings, BLACK, Close), (Skirt, pick(rng, &WOOLS), Fitted)]
        } else if woman && roll > 0.72 {
            vec![(Boots, pick(rng, &LEATHERS), Close), (Leggings, BLACK, Close)]
        } else if roll > 0.8 {
            vec![(Boots, pick(rng, &LEATHERS), Close), (Jeans, pick(rng, &DENIMS), if woman { Close } else { Fitted })]
        } else {
            vec![(Trainers, pick(rng, &TRAINERS), Close), (Jeans, pick(rng, &DENIMS), if woman { Close } else { Fitted })]
        }
    } else if job == Job::Police {
        vec![(Boots, 0x101012, Close), (Trousers, 0x121318, Fitted)]
    } else {
        vec![(Shoes, 0x101012, Close), (Trousers, BLACK, Fitted)]
    };
    let roll = rng.f32();
    let tops = match job {
        Job::Shopping | Job::Sitting => match roll {
            _ if roll < 0.34 => vec![(TShirt, pick(rng, &SHIRTS), Close), (Coat, pick(rng, &COATS), Fitted)],
            _ if roll < 0.42 || (age > 50.0 && roll < 0.55) => vec![(Jumper, pick(rng, &KNITS), Fitted), (Overcoat, pick(rng, &WOOLS), Fitted)],
            _ if roll < 0.62 && age < 50.0 => vec![(Hoodie, pick(rng, &HOODS), Fitted)],
            _ if roll < 0.75 => vec![(TShirt, pick(rng, &SHIRTS), Close), (Fleece, pick(rng, &COATS), Fitted)],
            _ if roll < 0.92 || woman => vec![(Jumper, pick(rng, &KNITS), Fitted)],
            _ => vec![(Shirt, pick(rng, &SHIRTS), Fitted)],
        },
        // some of them in a fleece, for the chillers
        Job::Filling if roll < 0.35 => vec![(TShirt, BLUE, Close), (Fleece, BLUE, Fitted)],
        Job::Till(_) | Job::Filling | Job::Desk => vec![(Uniform, BLUE, Fitted)],
        // a yellow vest has "SECURITY" on it
        Job::Guard => vec![(Polo, BLACK, Fitted), (Vest, 0xb9c414, Fitted)],
        Job::Police => vec![(Polo, 0x121318, Fitted), (Vest, 0x15161a, Fitted)],
        // what these wear is a guess: there's no photograph of them
        Job::Cafe => vec![(Polo, BLACK, Fitted), (Apron, 0x26302a, Fitted)],
        Job::Cobbler => vec![(Shirt, 0x6f7f8c, Fitted), (Apron, 0x17181c, Fitted)],
        Job::Baker => vec![(Polo, WHITE, Fitted), (Apron, WHITE, Fitted)],
    };
    let clothes = woman.then_some((Bra, WHITE, Close)).into_iter().chain(feet).chain(tops).map(|(cut, color, fit)| Garment::new(cut, dye(color), fit)).collect();
    let hat = match (job, rng.f32()) {
        (Job::Police, _) => Some((Hat::Cap, dye(0x121318))),
        _ if !shopping => None,
        (_, roll) if roll < 0.17 => Some((Hat::Beanie, dye(pick(rng, &HATS)))),
        (_, roll) if roll < if woman { 0.18 } else { 0.27 } => Some((Hat::Cap, dye(pick(rng, &HATS)))),
        _ => None,
    };
    // most people past fifty wear glasses, and a good few before that
    let glasses = rng.f32() < if age > 50.0 { 0.55 } else { 0.24 };
    Person { clothes, age, hat, glasses, ..Person::new(build, height, rng.next_u64()) }
}

/// Somebody out in the town, dressed as whoever comes in from it is.
pub fn passer(rng: &mut Rng) -> Person {
    person(rng, Job::Shopping)
}

/// Somebody who works in one of their shops.
pub fn shop_staff(rng: &mut Rng) -> Person {
    person(rng, Job::Desk)
}

/// Somebody who works behind a bar.
pub fn bar_staff(rng: &mut Rng) -> Person {
    person(rng, Job::Cafe)
}

/// Eighteen of them as they come to be dressed, staff, guard and police last, for `--clothes <dir> shop` to picture.
pub fn a_few() -> Vec<Person> {
    let mut rng = Rng::new(11);
    let jobs = [Job::Shopping; 13].into_iter().chain([Job::Filling, Job::Till(0), Job::Guard, Job::Police, Job::Police]);
    jobs.map(|job| person(&mut rng, job)).collect()
}

/// Somebody going by outside.
pub fn stranger(rng: &mut Rng) -> Person {
    person(rng, Job::Shopping)
}

/// Where whoever's `k`th in the queue for a till stands, the first of them paying.
fn waits(till: usize, k: usize) -> Vec3 {
    Vec3::new(TILL_X[1] - 1.0 - 1.9 * k as f32, 0.0, plan::till_z(till) + 1.05)
}

/// Where whoever's on a till sits, on the far side of the belt from the customer.
fn stool(till: usize) -> Vec3 {
    Vec3::new(TILL_X[0] + 2.0, 0.0, plan::till_z(till) - 0.74)
}

/// Where staff who stay in one place stand.
fn post(job: Job, k: usize) -> Vec3 {
    match job {
        Job::Till(till) => stool(till),
        Job::Guard => WAY_IN + Vec3::new(-1.7, 0.0, 2.3),
        Job::Cafe => Vec3::new(53.2, 0.0, if k.is_multiple_of(2) { -6.4 } else { -9.2 }),
        Job::Cobbler => Vec3::new(33.7, 0.0, 20.8),
        Job::Baker => plan::BAKERY + Vec3::X * if k.is_multiple_of(2) { -1.7 } else { 1.7 },
        _ => plan::DESK[0].lerp(plan::DESK[1], 0.3 + 0.4 * (k % 2) as f32) + Vec3::X * (plan::DESK_DEPTH + 0.5),
    }
}

/// The way those who stay in one place face.
fn way_of(job: Job) -> Vec3 {
    match job {
        Job::Cafe | Job::Cobbler => Vec3::X,
        Job::Baker => Vec3::Z,
        _ => Vec3::NEG_X,
    }
}

fn yaw_of(way: Vec3) -> f32 {
    way.x.atan2(way.z)
}

/// Where they can walk, as it was at the end of the world's last step.
fn sales_floor(ctx: &Context) -> Ground {
    Ground::new(ctx, Vec2::new(plan::WEST - 0.5, plan::NORTH - 0.5), Vec2::new(74.0, plan::SOUTH + 0.5), 0.0)
}

/// Where there's room to stand at a bay, and which way the bay is from there.
fn at_the_shelves(ground: &Ground) -> Vec<(Vec3, Vec3)> {
    let mut shelves = Vec::new();
    for row in plan::rows() {
        for k in 0..row.bays {
            let at = row.from + row.along * BAY * k as f32 + row.facing * (row.depth + plan::STAND_OFF);
            if ground.nearest(at).is_some_and(|p| p.distance(at) < 0.5) {
                shelves.push((at, -row.facing));
            }
        }
    }
    shelves
}

pub fn build(ctx: &mut Context) -> People {
    let began = std::time::Instant::now();
    // what's just been built is only there to be found once the world's gone on a moment
    ctx.step_physics(1e-3);
    let ground = sales_floor(ctx);
    let shelves = at_the_shelves(&ground);
    let mut people = People {
        ground,
        all: Vec::new(),
        queues: vec![Vec::new(); TILLS],
        checkouts: vec![None; plan::self_checkouts().len()],
        shelves,
        seats: Vec::new(),
        rng: Rng::new(0x7E5C0),
        learnt: ctx.news(0).last().map_or(0, |n| n.number),
        calls: Vec::new(),
        scene: None,
        reached: None,
        said: None,
        last: -1e6,
        called: None,
        sent: -1e6,
        coming: Vec::new(),
        heat: 0.0,
        law: true,
        spread: 0.0,
        asked: 0,
        frame: 0,
    };
    for k in 0..CUSTOMERS - ARRIVING + FILLERS {
        let job = if k < CUSTOMERS - ARRIVING { Job::Shopping } else { Job::Filling };
        let (at, facing) = pick(&mut people.rng, &people.shelves);
        let list = 1 + (people.rng.next_u64() % 6) as usize;
        let mut someone = people.someone(ctx, job, at, facing, list);
        someone.doing = Doing::Looking { until: ctx.time + (k % 11) as f32 * 1.7, next: 0.0, facing };
        people.all.push(someone);
    }
    for k in 0..ARRIVING {
        // strung out between the pavilion's doors and the way in, not in step or in line, and off to their first shelf at once
        let along = HOME.lerp(WAY_IN + Vec3::X * 3.0, (k as f32 + people.rng.f32() * 0.7) / ARRIVING as f32);
        let at = along + Vec3::Z * people.rng.range(-1.3, 1.3);
        let at = people.ground.nearest(at).unwrap_or(along);
        let list = 3 + (people.rng.next_u64() % 6) as usize;
        let mut someone = people.someone(ctx, Job::Shopping, at, Vec3::NEG_X, list);
        someone.doing = Doing::Looking { until: ctx.time, next: ctx.time + 1.0, facing: Vec3::NEG_X };
        people.all.push(someone);
    }
    let staff = OPEN.map(Job::Till).into_iter().chain([Job::Desk, Job::Desk, Job::Guard, Job::Cafe, Job::Cafe, Job::Cobbler, Job::Baker, Job::Baker]);
    for job in staff {
        let (at, facing) = (post(job, people.all.len()), if matches!(job, Job::Till(_)) { Vec3::Z } else { way_of(job) });
        let someone = people.someone(ctx, job, at, facing, 0);
        people.all.push(someone);
    }
    people.seats = super::outside::seats();
    for (at, facing) in people.seats.clone() {
        let someone = people.someone(ctx, Job::Sitting, at, facing, 0);
        people.all.push(someone);
    }
    // the clothes of each build take a good while to cut the first time, which isn't to be when somebody's shot
    let mut kinds: Vec<(Build, Vec<Garment>)> = Vec::new();
    for (_, puppet) in ctx.puppets() {
        let kind = (puppet.person.build, puppet.person.clothes.clone());
        if !kinds.iter().any(|(build, clothes)| *build == kind.0 && clothes.len() == kind.1.len()) {
            kinds.push(kind);
        }
    }
    ctx.make_stand_ins();
    ctx.make_figures();
    kinds.iter().for_each(|(build, clothes)| prepare(*build, clothes));
    println!("people: {} of them, {} places at shelves, {:.2} s", people.all.len(), people.shelves.len(), began.elapsed().as_secs_f32());
    people
}

impl People {
    fn someone(&mut self, ctx: &mut Context, job: Job, at: Vec3, facing: Vec3, list: usize) -> Someone {
        let rng = &mut self.rng;
        let who = person(rng, job);
        let slow = if who.age > 65.0 { 0.75 } else { 1.0 };
        let pushes_one = job == Job::Shopping && rng.f32() < 0.62;
        let full = (5 - list.min(5)).min(trolley::FILLS - 1);
        Someone {
            id: Some(ctx.spawn_puppet(who, at, yaw_of(facing))),
            folk: None,
            job,
            doing: Doing::AtWork,
            way: VecDeque::new(),
            list,
            pace: rng.range(0.85, 1.35) * slow,
            nerve: if job == Job::Guard { 1.0 } else { rng.f32() },
            // left alongside them, clear of the shelf
            trolley: pushes_one.then(|| Trolley::new(ctx, at - facing * 0.45 + facing.cross(Vec3::Y) * trolley::AHEAD, yaw_of(facing.cross(Vec3::Y)), full)),
            fright: None,
            since: (at, ctx.time),
            pushes: 0.0,
            asks: 0.0,
        }
    }

    fn at(&self, ctx: &Context, k: usize) -> Option<Vec3> {
        match &self.all[k].folk {
            Some(folk) => folk.position(ctx),
            None => ctx.puppet(self.all[k].id?).map(|p| p.at()),
        }
    }

    /// Sends the `k`th of them to `to`, if there's a way there.
    fn go(&mut self, ctx: &Context, k: usize, to: Vec3, stop: Stop) {
        // whoever there's no way for doesn't ask again every frame, or a few of them have everybody else stood waiting for theirs
        let Some(from) = self.at(ctx, k).filter(|_| self.asked < WAYS && ctx.time > self.all[k].asks) else { return };
        self.asked += 1;
        let Some(way) = self.ground.way(from, to) else {
            self.all[k].asks = ctx.time + 1.0;
            return;
        };
        let someone = &mut self.all[k];
        someone.way = way.into();
        someone.doing = if stop == Stop::Home && someone.fright.is_some() { Doing::Running } else { Doing::Walking(stop) };
        someone.since = (from, ctx.time);
    }

    fn go_home(&mut self, ctx: &Context, k: usize) {
        self.go(ctx, k, HOME + Vec3::Z * ((k % 5) as f32 * 0.6 - 1.2), Stop::Home);
    }

    /// Where they go next, once they've got what they came to a shelf for.
    fn onward(&mut self, ctx: &Context, k: usize) {
        if self.asked >= WAYS {
            return;
        }
        let here = self.at(ctx, k).unwrap_or_default();
        if self.all[k].job == Job::Filling || self.all[k].list > 0 {
            // most of what anyone wants next isn't far from what they've just had
            let choices: [(Vec3, Vec3); 3] = std::array::from_fn(|_| pick(&mut self.rng, &self.shelves));
            let (at, facing) = choices.into_iter().min_by(|a, b| a.0.distance(here).total_cmp(&b.0.distance(here))).unwrap();
            self.all[k].list = self.all[k].list.saturating_sub(1);
            return self.go(ctx, k, at, Stop::Shelf(facing));
        }
        let few = self.all[k].trolley.as_ref().is_none_or(|t| t.full < 2);
        if let Some(c) = self.checkouts.iter().position(|c| c.is_none()).filter(|_| few) {
            let (at, facing) = plan::self_checkouts()[c];
            self.go(ctx, k, at + facing * 0.85, Stop::Checkout(c));
            if self.all[k].doing == Doing::Walking(Stop::Checkout(c)) {
                self.checkouts[c] = Some(k);
            }
            return;
        }
        let manned = |till: &usize| self.all.iter().any(|s| s.job == Job::Till(*till) && s.doing == Doing::AtWork && s.folk.is_none());
        match OPEN.into_iter().filter(manned).min_by_key(|&till| self.queues[till].len()) {
            Some(till) => self.go(ctx, k, waits(till, self.queues[till].len().min(3)), Stop::Till(till)),
            None => self.go_home(ctx, k),
        }
    }

    /// Takes them out of whatever queue they're in.
    fn step_out(&mut self, k: usize) {
        self.queues.iter_mut().for_each(|q| q.retain(|&other| other != k));
        self.checkouts.iter_mut().filter(|c| **c == Some(k)).for_each(|c| *c = None);
    }

    /// `player` is which of the context's people is being played.
    pub fn update(&mut self, ctx: &mut Context, dt: f32, player: Option<usize>) {
        self.asked = 0;
        self.frame = self.frame.wrapping_add(1);
        self.listen(ctx, dt);
        self.police(ctx, player);
        let places: Vec<Option<(Vec3, Vec3)>> = (0..self.all.len())
            .map(|k| Some((self.at(ctx, k)?, self.all[k].id.and_then(|id| ctx.puppet(id)).map_or(Vec3::ZERO, |p| p.velocity()))))
            .collect();
        for k in 0..self.all.len() {
            // one that's just been hurt has a body of their own from now on
            let woken = self.all[k].id.filter(|&id| ctx.puppet(id).is_none()).and_then(|id| ctx.woken(id));
            if let Some(h) = woken {
                self.step_out(k);
                let folk = Folk::new(ctx, h, 40 + k as u64);
                let someone = &mut self.all[k];
                (someone.id, someone.folk) = (None, Some(folk));
                someone.fright.get_or_insert((ctx.time, someone.since.0));
                someone.since.1 = 0.0;
            }
            if self.all[k].folk.is_some() {
                self.drive(ctx, k, dt, player);
            } else {
                self.carry_on(ctx, k, dt, &places, player.is_some_and(|p| ctx.suspected(p)));
            }
        }
    }

    /// Takes in what's gone off since last time, and passes word round.
    fn listen(&mut self, ctx: &mut Context, dt: f32) {
        let now = ctx.time;
        for news in ctx.news(self.learnt) {
            self.learnt = news.number;
            let who = |s: &Someone| match news.who {
                Observer::Puppet(id) => s.id == Some(id),
                Observer::Human(h) => s.folk.as_ref().is_some_and(|f| f.human() == h),
            };
            let Some(k) = self.all.iter().position(who) else { continue };
            let Some(far) = self.at(ctx, k).map(|at| at.distance(news.at)) else { continue };
            let (bad, says) = match news.learnt {
                Learnt::Heard { bang: true } => (0.04, None),
                // a thump or a cry isn't anything to run from: somebody goes to see, and the rest look up
                Learnt::Heard { bang: false } => {
                    self.go_and_see(ctx, k, news.at);
                    continue;
                }
                Learnt::Shooting { .. } => (0.4, Some("Somebody's shooting!")),
                Learnt::Saw { .. } => (0.5, Some("Somebody's been attacked!")),
                Learnt::Found { first, .. } => (0.6, first.then_some("Somebody's found a body!")),
                Learnt::Blood { first } => (0.25, first.then_some("Somebody's found blood")),
            };
            self.last = now;
            if let Some(says) = says {
                self.said = Some((says, now + 5.0));
            }
            // whoever can still ring will, once they're out of it
            self.calls.push((now + self.rng.range(RINGS[0], RINGS[1]), k, news.at, bad));
            if self.all[k].fright.is_none() {
                // as long as it takes to sink in, longer for a bang the further off it is
                let after = self.rng.range(0.15, 0.6) + if matches!(news.learnt, Learnt::Heard { .. }) { far / 340.0 + far * self.rng.range(0.0, 0.07) } else { 0.0 };
                self.all[k].fright = Some((now + after, news.at));
            }
        }
        let due: Vec<(f32, usize, Vec3, f32)> = self.calls.extract_if(.., |c| now > c.0).collect();
        for (_, k, at, bad) in due {
            // the dead ring nobody
            if self.all[k].folk.as_ref().is_some_and(|f| !ctx.humans[f.human()].vitals.conscious) {
                continue;
            }
            self.heat += bad;
            self.scene = Some(at);
        }
        self.heat = (self.heat - 0.004 * dt).clamp(0.0, 3.0);
        // someone who sees people run runs too
        if now > self.spread {
            self.spread = now + 0.3;
            let running: Vec<(Vec3, Vec3)> = (0..self.all.len()).filter(|&k| self.all[k].doing == Doing::Running).filter_map(|k| Some((self.at(ctx, k)?, self.all[k].fright?.1))).collect();
            for someone in self.all.iter_mut().filter(|s| s.fright.is_none()) {
                let Some((at, ahead)) = someone.id.and_then(|id| ctx.puppet(id)).map(|p| (p.at(), p.ahead())) else { continue };
                let seen = running.iter().find(|(p, _)| p.distance(at) < 9.0 && ((*p - at).dot(ahead) > 0.0 || p.distance(at) < 3.0));
                someone.fright = seen.map(|&(_, from)| (now + self.rng.range(0.3, 1.6), from));
            }
        }
        if now - self.last > CALMS {
            self.called = None;
            self.heat = self.heat.min(0.5);
            for someone in self.all.iter_mut().filter(|s| s.doing != Doing::Running) {
                someone.fright = None;
                if matches!(someone.doing, Doing::Cowering | Doing::Frozen(_)) {
                    someone.doing = Doing::Looking { until: now + 3.0, next: 0.0, facing: Vec3::Z };
                }
            }
        }
    }

    /// Somebody with the nerve for it, and nothing that keeps them where they are, goes to see what a noise was.
    fn go_and_see(&mut self, ctx: &Context, k: usize, at: Vec3) {
        let someone = &self.all[k];
        let free = matches!(someone.doing, Doing::Walking(Stop::Shelf(_)) | Doing::Looking { .. }) || someone.job == Job::Guard && someone.doing == Doing::AtWork;
        let going = self.all.iter().filter(|s| matches!(s.doing, Doing::Walking(Stop::See(p)) if p.distance(at) < 4.0)).count();
        if free && someone.fright.is_none() && someone.folk.is_none() && someone.nerve > 0.4 && going < 2 {
            self.go(ctx, k, at, Stop::See(at));
        }
    }

    /// One who's a puppet: on with what they were doing, or out of here.
    fn carry_on(&mut self, ctx: &mut Context, k: usize, dt: f32, places: &[Option<(Vec3, Vec3)>], playing: bool) {
        let now = ctx.time;
        if let Doing::Away(until) = self.all[k].doing {
            if now > until && now - self.last > CALMS {
                self.come_in(ctx, k);
            }
            return;
        }
        let Some(id) = self.all[k].id else { return };
        let Some((at, ahead)) = ctx.puppet(id).map(|p| (p.at(), p.ahead())) else { return };
        if let Some((when, from)) = self.all[k].fright.filter(|f| now > f.0) {
            match self.all[k].doing {
                Doing::Running | Doing::Cowering => {}
                Doing::Frozen(until) if now < until => {}
                Doing::Frozen(_) if self.all[k].nerve < 0.13 && from.distance(at) > 4.0 => self.all[k].doing = Doing::Cowering,
                // the guard goes for whoever it is, which takes a body
                Doing::Frozen(_) if self.all[k].job == Job::Guard && playing => {
                    ctx.wake(id);
                    return;
                }
                // or, if nobody can say who it was, to see what's happened
                Doing::Frozen(_) if self.all[k].job == Job::Guard => {
                    self.all[k].fright = None;
                    self.go(ctx, k, from, Stop::See(from));
                    if !matches!(self.all[k].doing, Doing::Walking(_)) {
                        self.all[k].doing = Doing::AtWork;
                    }
                }
                Doing::Frozen(_) => {
                    self.go_home(ctx, k);
                    // with no way out they get down where they are
                    if now < self.all[k].asks {
                        self.all[k].doing = Doing::Cowering;
                    }
                }
                _ => {
                    // it sinks in, and whatever they were at is dropped
                    self.step_out(k);
                    self.all[k].doing = Doing::Frozen(when + 0.25 + 1.1 * (1.0 - self.all[k].nerve));
                    if let Some(trolley) = self.all[k].trolley.take() {
                        trolley.let_go(ctx);
                    }
                }
            }
        }
        let Some(mut moves) = self.moves(ctx, k, id, at, ahead, places) else { return };
        if moves.walk.length_squared() > 0.0025 && now > self.all[k].pushes {
            moves.walk = self.round_others(k, at, moves.walk, places);
        }
        // getting nowhere: they look at what's there now, and find another way
        let since = self.all[k].since;
        if !matches!(self.all[k].doing, Doing::Walking(_) | Doing::Running) || at.distance(since.0) > 0.5 {
            self.all[k].since = (at, now);
        } else if now - since.1 > 2.5 {
            self.all[k].since = (at, now);
            self.all[k].pushes = now + 1.5;
            self.ground.look_near(ctx, at, 2.0);
            match (self.all[k].way.back().copied(), self.all[k].doing) {
                (Some(to), Doing::Walking(stop)) => self.go(ctx, k, to, stop),
                _ => self.go_home(ctx, k),
            }
        }
        if let Some(trolley) = &self.all[k].trolley {
            if matches!(self.all[k].doing, Doing::Looking { .. } | Doing::Paying { .. }) {
                trolley.stand(ctx);
            } else {
                moves.walk *= 0.92;
                if moves.hands.iter().all(|h| h.is_none()) {
                    moves.hands = [0, 1].map(|hand| Some(Hold::new(hand, Vec3::new(if hand == 0 { 0.19 } else { -0.19 }, 1.02, 0.36), Vec3::new(0.0, -0.25, 1.0), Vec3::NEG_Y, 0.85)));
                }
                trolley.wheel(ctx, at + ahead * trolley::AHEAD, yaw_of(ahead), dt);
            }
        }
        if let Some(puppet) = ctx.puppet_mut(id) {
            (puppet.walk, puppet.face, puppet.look, puppet.hands) = (moves.walk, moves.face, moves.look, moves.hands);
            (puppet.crouch, puppet.lean, puppet.seat) = (moves.crouch, moves.lean, moves.seat);
        }
    }

    /// What they do this frame; none if they've gone.
    fn moves(&mut self, ctx: &mut Context, k: usize, id: PuppetId, at: Vec3, ahead: Vec3, places: &[Option<(Vec3, Vec3)>]) -> Option<Moves> {
        let now = ctx.time;
        let mut m = Moves::default();
        let someone = &mut self.all[k];
        let on_way = |way: &mut VecDeque<Vec3>| {
            while way.front().is_some_and(|next| next.distance(at) < if way.len() > 1 { 0.45 } else { 0.14 }) {
                way.pop_front();
            }
            way.front().map(|next| ((*next - at).with_y(0.0), way.len() == 1))
        };
        // somewhere different to look every couple of seconds
        let turn = (now * 0.45 + k as f32 * 7.31) as u32;
        let some = |n: u32| (turn.wrapping_mul(2_654_435_761).wrapping_add(n.wrapping_mul(0x9E37_79B1)) >> 16) as f32 / 65536.0;
        match someone.doing {
            Doing::Walking(stop) => match on_way(&mut someone.way) {
                Some((to, last)) => m.walk = to.normalize_or_zero() * someone.pace * if last { (to.length() * 1.6).clamp(0.25, 1.0) } else { 1.0 },
                None => match stop {
                    Stop::Shelf(facing) => {
                        let stays = self.rng.range(4.0, 13.0) * if someone.job == Job::Filling { 3.0 } else { 1.0 };
                        someone.doing = Doing::Looking { until: now + stays, next: 0.0, facing };
                    }
                    Stop::Till(till) => {
                        someone.doing = Doing::Queueing(till);
                        self.queues[till].push(k);
                    }
                    Stop::Checkout(c) => someone.doing = Doing::Paying { until: now + self.rng.range(14.0, 34.0), facing: -plan::self_checkouts()[c].1 },
                    Stop::Post => someone.doing = Doing::AtWork,
                    // there: a look round, and on with what they were at if there's nothing
                    Stop::See(what) => {
                        let facing = (what - at).with_y(0.0).try_normalize().unwrap_or(ahead);
                        someone.doing = if someone.job == Job::Guard { Doing::AtWork } else { Doing::Looking { until: now + 4.0, next: now + 9.0, facing } };
                    }
                    Stop::Home => {
                        self.gone(ctx, k, 2.0, 14.0);
                        return None;
                    }
                },
            },
            Doing::Looking { until, next, facing } => {
                m.face = Some(facing);
                let (across, up) = (some(1) - 0.5, some(2));
                m.look = Some(at + facing * 0.75 + facing.cross(Vec3::Y) * across * 1.1 + Vec3::Y * (0.45 + 1.25 * up));
                let filling = someone.job == Job::Filling;
                if next == 0.0 {
                    someone.doing = Doing::Looking { until, next: now + self.rng.range(1.2, if filling { 2.5 } else { 6.0 }), facing };
                } else if now > next && ahead.dot(facing) > 0.9 {
                    // a hand out for something now and then, and it's off the shelf and in the trolley
                    let low = (k + next as usize).is_multiple_of(4);
                    let wanted = at + facing * 0.62 + Vec3::Y * if low { 0.66 } else { 1.05 + 0.06 * (next as usize % 6) as f32 };
                    let hand = k % 2;
                    let puppet = ctx.puppet(id)?;
                    let there = puppet.reached()[hand] > 0.98 && now > next + 0.75;
                    m.hands[hand] = Some(Hold::new(hand, puppet.to_local(wanted), Vec3::new(0.0, 0.1, 1.0), Vec3::NEG_Y, 0.55));
                    m.look = Some(wanted);
                    (m.crouch, m.lean) = if low { (0.55, 0.25) } else { (0.0, 0.08) };
                    if there {
                        if !filling {
                            if let Some(taken) = ctx.take_goods(wanted - facing * 0.25, facing, 0.7) {
                                ctx.despawn(taken);
                            }
                            if let Some(trolley) = someone.trolley.take() {
                                let full = (trolley.full + (k + next as usize) % 2).min(trolley::FILLS - 1);
                                someone.trolley = Some(trolley.filled(ctx, full));
                            }
                        }
                        someone.doing = Doing::Looking { until, next: now + self.rng.range(1.5, 7.0), facing };
                    }
                } else if now > until && someone.fright.is_none() {
                    self.onward(ctx, k);
                }
            }
            Doing::Queueing(till) => {
                let place = self.queues[till].iter().position(|&other| other == k).unwrap_or(0);
                let to = (waits(till, place) - at).with_y(0.0);
                if to.length() > 0.12 {
                    m.walk = to.normalize() * (to.length() * 1.5).min(0.9);
                } else if place == 0 {
                    someone.doing = Doing::Paying { until: now + self.rng.range(9.0, 24.0), facing: Vec3::NEG_Z };
                }
                m.face = Some(Vec3::X);
                m.look = Some(at + Vec3::new(3.0, 1.0 + 0.6 * some(3), 4.0 * some(4) - 2.0));
            }
            Doing::Paying { until, facing } => {
                m.face = Some(facing);
                m.look = Some(at + facing * 0.8 + Vec3::Y * 1.05);
                // things over one by one
                let swing = (now * 2.6 + k as f32).sin();
                m.hands[0] = Some(Hold::new(0, Vec3::new(0.16 + 0.16 * swing, 1.0, 0.42), Vec3::new(-0.1, -0.1, 1.0), Vec3::NEG_Y, 0.5));
                m.hands[1] = (swing > -0.2).then(|| Hold::new(1, Vec3::new(-0.2, 0.98, 0.36), Vec3::new(0.1, -0.1, 1.0), Vec3::NEG_Y, 0.4));
                if now > until {
                    self.go_home(ctx, k);
                    if self.all[k].doing == Doing::Walking(Stop::Home) {
                        self.step_out(k);
                    }
                }
            }
            Doing::AtWork => match someone.job {
                Job::Till(till) => {
                    m.seat = Some(Seat(0.6));
                    m.face = Some(Vec3::Z);
                    let serving = self.queues[till].first().is_some_and(|&c| places[c].is_some_and(|p| p.0.distance(waits(till, 0)) < 0.5));
                    if serving {
                        // off the belt, over the scanner and on to the packing end
                        let along = (now * 0.62 + till as f32 * 0.37).fract();
                        let x = 0.36 - 0.72 * along;
                        let hold = |hand: usize| Some(Hold::new(hand, Vec3::new(x, 0.98 + 0.05 * (along * 6.3).sin(), 0.46), Vec3::Z, Vec3::NEG_Y, 0.6));
                        m.hands = if along < 0.5 { [hold(0), None] } else { [None, hold(1)] };
                        m.look = Some(at + Vec3::new(x, 0.95, 0.5));
                    } else {
                        m.look = Some(at + Vec3::new(8.0 * some(5) - 4.0, 1.4, 3.0));
                    }
                }
                Job::Guard => {
                    m.face = Some(Vec3::new(1.0, 0.0, -0.4));
                    m.look = Some(at + Vec3::new(4.0, 1.4, 10.0 * some(6) - 5.0));
                    // hands behind the back
                    m.hands = [1.0, -1.0].map(|side: f32| Some(Hold::new((side < 0.0) as usize, Vec3::new(0.05 * side, 0.95, -0.17), Vec3::new(-side, -0.3, 0.0), Vec3::NEG_Z, 0.5)));
                }
                // sat down with something hot, each with a hand to it now and then
                Job::Sitting => {
                    let facing = self.seats.iter().min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at))).map_or(ahead, |seat| seat.1);
                    m.seat = Some(Seat(0.46));
                    m.face = Some(facing);
                    m.look = Some(at + facing * 1.4 + facing.cross(Vec3::Y) * (some(9) - 0.5) * 1.6 + Vec3::Y * (0.75 + 0.5 * some(10)));
                    m.hands[0] = (some(11) < 0.6).then(|| Hold::new(0, Vec3::new(0.12, 0.82, 0.34), Vec3::Z, Vec3::NEG_Y, 0.4));
                }
                job => {
                    m.face = Some(way_of(job));
                    m.look = Some(at + ahead * 2.0 + Vec3::new(0.0, 1.0, 3.0 * some(7) - 1.5));
                    m.hands[1] = (some(8) < 0.4).then(|| Hold::new(1, Vec3::new(-0.16, 1.0, 0.38), Vec3::Z, Vec3::NEG_Y, 0.4));
                }
            },
            Doing::Frozen(_) => {
                m.look = someone.fright.map(|f| f.1 + Vec3::Y);
                m.face = m.look.map(|l| (l - at).with_y(0.0));
                m.hands = [1.0, -1.0].map(|side: f32| Some(Hold::new((side < 0.0) as usize, Vec3::new(0.16 * side, 1.32, 0.24), Vec3::new(-0.3 * side, 1.0, 0.1), Vec3::Z, 0.2)));
            }
            Doing::Running => match on_way(&mut someone.way) {
                Some((to, _)) => m.walk = to.normalize_or_zero() * (2.9 + 1.7 * someone.nerve) * if someone.pace < 0.9 { 0.75 } else { 1.0 },
                None => {
                    self.gone(ctx, k, 5.0, 40.0);
                    return None;
                }
            },
            Doing::Cowering => {
                (m.crouch, m.lean) = (1.0, 0.55);
                m.hands = [1.0, -1.0].map(|side: f32| Some(Hold::new((side < 0.0) as usize, Vec3::new(0.12 * side, 1.02, 0.3), Vec3::new(-0.4 * side, 1.0, -0.3), Vec3::NEG_Z, 0.3)));
                m.look = Some(at + ahead * 0.6);
            }
            Doing::Away(_) => return None,
        }
        Some(m)
    }

    /// `walk` turned to go round whoever's in the way, on the left as people here do, and slowed behind them if there's no
    /// getting round.
    fn round_others(&self, k: usize, at: Vec3, walk: Vec3, places: &[Option<(Vec3, Vec3)>]) -> Vec3 {
        let pace = walk.length();
        let way = walk / pace;
        let left = Vec3::Y.cross(way);
        let reach = 1.5 + 0.5 * pace;
        let front = if self.all[k].trolley.is_some() { trolley::AHEAD } else { 0.0 };
        let (mut aside, mut slow) = (0.0f32, 1.0f32);
        for &(other, moving) in places.iter().enumerate().filter(|(other, _)| *other != k).filter_map(|(_, p)| p.as_ref()) {
            let off = other - at;
            let (ahead, side) = (off.dot(way) - front, off.dot(left));
            if ahead < -0.2 || ahead > reach || side.abs() > 0.62 {
                continue;
            }
            let near = 1.0 - ahead.max(0.0) / reach;
            aside += if side > 0.12 { -near } else { near };
            if ahead < 0.75 {
                slow = slow.min((moving.dot(way) / pace).clamp(0.12, 1.0));
            }
        }
        // nobody running for their life waits their turn at the door
        if self.all[k].doing == Doing::Running {
            slow = slow.max(0.65);
        }
        let turned = (way + left * aside.clamp(-1.0, 1.0) * 0.8).normalize();
        // not into a shelf to get past
        if self.ground.free(at + turned * 0.5) { turned * pace * slow } else { walk * slow }
    }

    /// Out of the doors and away, till they or somebody else comes in after that many seconds at least and at most.
    fn gone(&mut self, ctx: &mut Context, k: usize, least: f32, most: f32) {
        self.step_out(k);
        let someone = &mut self.all[k];
        if let Some(id) = someone.id.take() {
            ctx.remove_puppet(id);
        }
        if let Some(trolley) = someone.trolley.take() {
            ctx.despawn(trolley.object);
        }
        someone.fright = None;
        someone.doing = Doing::Away(ctx.time + self.rng.range(least, most));
    }

    /// Someone new in place of whoever that was, or another member of staff to do what they did.
    fn come_in(&mut self, ctx: &mut Context, k: usize) {
        let job = self.all[k].job;
        // whoever was sitting in the cafe has gone somewhere quieter
        if self.asked >= WAYS || matches!(job, Job::Police | Job::Sitting) {
            return;
        }
        let list = 3 + (self.rng.next_u64() % 6) as usize;
        self.all[k] = self.someone(ctx, job, HOME + Vec3::Z * ((k % 5) as f32 * 0.6 - 1.2), Vec3::NEG_X, list);
        match job {
            Job::Shopping | Job::Filling => {
                // if no way's been found yet they'll ask again from where they are
                self.all[k].doing = Doing::Looking { until: ctx.time, next: ctx.time + 1.0, facing: Vec3::NEG_X };
                self.onward(ctx, k);
            }
            _ => self.go(ctx, k, post(job, k), Stop::Post),
        }
    }

    /// One who has a body of their own: `Folk` has them fight, flee or nurse what they've got, and this knows the way out.
    fn drive(&mut self, ctx: &mut Context, k: usize, dt: f32, player: Option<usize>) {
        let now = ctx.time;
        let Some(at) = self.at(ctx, k).map(|at| at.with_y(0.0)) else { return };
        if let Some(trolley) = self.all[k].trolley.take() {
            trolley.let_go(ctx);
        }
        let h = self.all[k].folk.as_ref().unwrap().human();
        if !ctx.humans[h].vitals.alive || !ctx.humans[h].vitals.conscious {
            return self.all[k].folk.as_mut().unwrap().update(ctx, Vec3::ZERO, dt);
        }
        let law = matches!(self.all[k].job, Job::Guard | Job::Police);
        // they go for whoever somebody saw at it, and otherwise to where they've been told to come
        let quarry = player.filter(|&p| law && ctx.suspected(p));
        let scene = self.scene.filter(|_| law && quarry.is_none());
        if scene.is_some_and(|s| s.distance(at) < 3.0) {
            let reached = *self.reached.get_or_insert(now);
            if now - reached > LOOKS_ROUND {
                (self.scene, self.reached) = (None, None);
                self.heat = self.heat.min(0.6);
            }
        }
        if now - self.all[k].since.1 > 1.6 && self.asked < WAYS {
            let hips = quarry.and_then(|p| ctx.world.body(ctx.objects.get(*ctx.humans[p].parts.first()?)?.body?)).map(|b| b.position.with_y(0.0));
            self.asked += 1;
            self.all[k].way = self.ground.way(at, hips.or(scene).unwrap_or(HOME)).unwrap_or_default().into();
            self.all[k].since = (at, now);
        }
        let someone = &mut self.all[k];
        while someone.way.front().is_some_and(|p| p.distance(at) < 0.6) {
            someone.way.pop_front();
        }
        let way = someone.way.front().map_or(Vec3::ZERO, |p| (*p - at).normalize_or_zero());
        let pace = if quarry.or(scene.map(|_| 0)).is_some() { 2.4 } else if someone.fright.is_some() { 2.6 } else { someone.pace };
        let folk = someone.folk.as_mut().unwrap();
        if quarry.is_some() {
            folk.temper = Temper::Bold;
            folk.hunting = quarry;
        }
        folk.update(ctx, way * pace, dt);
        if quarry.is_none() && at.distance(HOME) < 2.5 {
            // got away
            retire(ctx, h);
            someone.folk = None;
            self.gone(ctx, k, 20.0, 40.0);
        } else if quarry.is_none() && scene.is_none() && self.frame.wrapping_add(k as u32).is_multiple_of(45) {
            // only knocked into, or missed: with nothing the matter they needn't be a body any more, and run or go on from there
            if let Some(id) = ctx.rest(h) {
                let someone = &mut self.all[k];
                (someone.folk, someone.id) = (None, Some(id));
                someone.doing = Doing::Frozen(now);
                if someone.fright.is_none() {
                    someone.doing = Doing::Looking { until: now + 1.0, next: now + 2.0, facing: Vec3::Z };
                }
            }
        }
    }

    /// Armed police by the mall in twos, more of them the longer it goes on.
    fn police(&mut self, ctx: &mut Context, player: Option<usize>) {
        for id in std::mem::take(&mut self.coming) {
            match ctx.woken(id).or_else(|| ctx.wake(id)) {
                Some(h) => self.arrive(ctx, h),
                None if ctx.puppet(id).is_some() => self.coming.push(id),
                None => {}
            }
        }
        if !self.law || self.heat < 1.0 || !player.is_some_and(|p| ctx.humans[p].vitals.alive) {
            return;
        }
        let called = *self.called.get_or_insert(ctx.time);
        let up = |s: &&Someone| s.job == Job::Police && s.folk.as_ref().is_some_and(|f| ctx.humans[f.human()].vitals.alive);
        if ctx.time - called < ANSWERS || ctx.time - self.sent < BETWEEN || self.all.iter().filter(up).count() + self.coming.len() + 2 > MOST_POLICE {
            return;
        }
        self.sent = ctx.time;
        for side in [-0.6, 0.6] {
            let who = person(&mut self.rng, Job::Police);
            self.coming.push(ctx.spawn_puppet(who, Vec3::new(65.4, 0.0, -13.6 + side), -FRAC_PI_2));
        }
    }

    /// One of them's there, armed.
    fn arrive(&mut self, ctx: &mut Context, h: usize) {
        let mut folk = Folk::new(ctx, h, self.rng.next_u64());
        let at = folk.position(ctx).unwrap_or_default();
        let gun = spawn_item(ctx, ItemKind::Gun(police_gun()), at + Vec3::Y * 1.1, Quat::from_rotation_y(-FRAC_PI_2));
        folk.take(ctx, gun);
        self.all.push(Someone {
            id: None,
            folk: Some(folk),
            job: Job::Police,
            doing: Doing::AtWork,
            way: VecDeque::new(),
            list: 0,
            pace: 1.3,
            nerve: 1.0,
            trolley: None,
            fright: None,
            since: (at, 0.0),
            pushes: 0.0,
            asks: 0.0,
        });
    }

    /// Says on the screen when they're on their way.
    pub fn draw(&self, ctx: &mut Context, wide: f32) {
        let line = |ctx: &mut Context, y: f32, color: Vec4, text: &str| {
            let long = Ui::text_width(15.0, text);
            let at = Vec2::new((0.5 * (wide - long)).floor(), y);
            ctx.ui.rect(at - Vec2::new(12.0, 6.0), Vec2::new(long + 24.0, 28.0), color);
            ctx.ui.text(at, 15.0, Vec4::new(0.95, 0.96, 1.0, 1.0), text);
        };
        if let Some((says, _)) = self.said.filter(|s| ctx.time < s.1) {
            line(ctx, 50.0, Vec4::new(0.25, 0.03, 0.02, 0.7), says);
        }
        let Some(called) = self.called.filter(|_| self.law) else { return };
        let left = ANSWERS - (ctx.time - called);
        let text = if left > 0.0 { format!("Police on their way  {left:.0} s") } else { "Armed police in the building".into() };
        line(ctx, 16.0, Vec4::new(0.02, 0.05, 0.2, 0.7), &text);
    }

    /// Who ought to be going somewhere or doing something about it now, by their place among everybody, and what: not those who
    /// stand where they are for a reason, look at a shelf, wait their turn or have gone down.
    pub fn busy(&self, ctx: &Context) -> Vec<(usize, Observer, String)> {
        let now = ctx.time;
        self.all.iter().enumerate().filter_map(|(k, s)| {
            if let Some(folk) = &s.folk {
                return ctx.is_up_and_about(folk).then(|| (k, Observer::Human(folk.human()), format!("{:?} {:?}", s.job, folk.mood)));
            }
            let busy = match s.doing {
                Doing::Walking(_) | Doing::Running => true,
                Doing::Frozen(until) => now > until,
                _ => false,
            };
            let what = match s.doing {
                Doing::Walking(_) => "walking",
                Doing::Running => "running",
                _ => "frozen with fright",
            };
            busy.then_some(())?;
            Some((k, Observer::Puppet(s.id?), format!("{:?} {what}", s.job)))
        }).collect()
    }

    /// Who's doing what, for a run nobody's watching.
    pub fn report(&self, ctx: &Context) -> String {
        let count = |f: fn(&Doing) -> bool| self.all.iter().filter(|s| s.folk.is_none() && f(&s.doing)).count();
        let woken: Vec<usize> = self.all.iter().filter_map(|s| s.folk.as_ref()).map(|f| f.human()).collect();
        format!(
            "{} walking, {} at shelves, {} queueing, {} paying, {} at work, {} frozen, {} running, {} cowering, {} away, {} woken ({} dead), heat {:.2}",
            count(|d| matches!(d, Doing::Walking(_))),
            count(|d| matches!(d, Doing::Looking { .. })),
            count(|d| matches!(d, Doing::Queueing(_))),
            count(|d| matches!(d, Doing::Paying { .. })),
            count(|d| *d == Doing::AtWork),
            count(|d| matches!(d, Doing::Frozen(_))),
            count(|d| *d == Doing::Running),
            count(|d| *d == Doing::Cowering),
            count(|d| matches!(d, Doing::Away(_))),
            woken.len(),
            woken.iter().filter(|&&h| !ctx.humans[h].vitals.alive).count(),
            self.heat,
        )
    }
}

fn police_gun() -> &'static Gun {
    GUNS.iter().find(|g| g.name == "5.56 rifle").expect("there's a rifle")
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::shop;

    #[test]
    fn the_town_takes_nobodys_place_at_the_shelves() {
        Context::with_hidden(|ctx| {
            shop::building(ctx);
            ctx.step_physics(1e-3);
            let alone = at_the_shelves(&sales_floor(ctx)).len();
            shop::outside::lay_streets(ctx, shop::START.0);
            ctx.step_physics(1e-3);
            let shelves = at_the_shelves(&sales_floor(ctx)).len();
            assert!(alone > 1000, "{alone} places at the shelves with no town there");
            assert_eq!(alone, shelves, "places at the shelves without the town and with it");
        });
    }
}
