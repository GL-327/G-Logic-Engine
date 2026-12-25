//! Who's out in the town: people going by on both pavements of the High Street and through the square, some in twos, some looking
//! in at a window, and a few stood talking, and fewer on Hagley Road all the way out to Oldswinford. They're puppets like the shop's,
//! till something happens to one of them. That there are people about is in every photograph of it; how many and who is a guess.

use super::outside::ground::surface;
use super::people;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::physics::{BodyKind, Rng};
use glengine::{retire, Context, Folk, Hold, Learnt, Observer, Person, PuppetId};

/// How many go round, and how many of those have somebody with them.
const WALKING: usize = 48;
const IN_TWOS: usize = 9;
/// And on Hagley Road.
const WALKING_OUT: usize = 30;
const OUT_IN_TWOS: usize = 6;
/// Where people stand talking: the middle of them, and how many.
const TALKING: [(f32, f32, usize); 2] = [(88.5, -26.6, 3), (225.6, 77.6, 2)];
/// Round the town: down one pavement from the square, up the other and by the front of the mall. The middle of the way, x and z in
/// `plan`'s frame, and how far there's pavement either side of it, all m: measured off `streets_data`.
#[rustfmt::skip]
const ROUND: [(f32, f32, f32); 75] = [
    (122.5, -15.5, 1.1), (129.5, -9.8, 1.1), (136.5, -4.2, 1.0), (143.5, 1.7, 1.1), (150.4, 7.5, 1.1), (157.2, 13.3, 0.8), (164.2, 19.3, 1.0),
    (171.1, 25.1, 1.3), (177.9, 31.0, 1.4), (184.5, 37.1, 1.3), (191.0, 43.3, 1.3), (197.6, 49.5, 1.4), (204.9, 55.7, 2.0), (211.1, 62.2, 1.9),
    (217.3, 68.7, 1.9), (223.4, 75.3, 1.7), (229.6, 81.8, 1.5), (235.5, 88.5, 1.3), (241.4, 95.3, 1.4), (247.3, 102.1, 1.4), (253.2, 108.9, 1.5),
    (259.3, 115.5, 1.5), (265.0, 122.4, 1.5), (270.4, 129.5, 0.9), (276.4, 136.2, 0.5), (282.7, 142.7, 0.4), (289.1, 149.0, 0.5), (295.4, 155.3, 0.7),
    (302.1, 161.4, 0.9), (308.7, 167.1, 1.5), (315.6, 172.9, 1.5), (308.6, 180.8, 1.8), (302.2, 174.5, 1.9), (295.7, 168.2, 1.6), (289.0, 161.8, 1.8),
    (282.7, 155.4, 1.9), (276.3, 149.1, 2.0), (270.3, 142.3, 1.7), (264.4, 135.6, 1.4), (258.3, 128.8, 1.3), (252.3, 122.0, 1.4), (246.4, 115.1, 1.2),
    (240.5, 108.3, 1.2), (234.6, 101.5, 1.3), (228.5, 94.9, 1.4), (222.3, 88.4, 1.6), (215.6, 82.3, 2.1), (209.7, 75.5, 1.6), (203.5, 68.9, 1.5),
    (197.3, 62.4, 1.5), (191.1, 56.3, 1.6), (184.4, 50.3, 1.7), (177.7, 44.3, 1.8), (171.1, 38.2, 1.9), (164.4, 32.1, 1.8), (157.6, 26.2, 1.8),
    (151.0, 20.4, 1.9), (144.1, 14.6, 1.9), (138.0, 7.9, 0.7), (131.1, 2.2, 0.6), (124.0, -3.4, 0.7), (117.0, -8.9, 0.9), (113.0, -12.6, 0.7),
    (110.0, -13.2, 1.0), (108.5, -22.8, 1.2), (101.0, -30.5, 1.2), (91.0, -31.0, 1.2), (80.0, -28.5, 1.5), (73.0, -28.0, 1.2), (74.0, -32.5, 1.2),
    (82.0, -34.0, 1.2), (91.0, -34.8, 1.0), (101.0, -33.6, 1.0), (110.0, -25.5, 1.2), (117.0, -20.5, 1.0),
];
/// How many lines there are along the pavement to walk on, and how far they keep from the fronts of the shops, m: anyone nearer
/// has a shoulder through the window.
const LANES: usize = 7;
const OFF: f32 = 0.45;
/// Further from the camera than this nobody's worked out, m: they stand still.
const FAR: f32 = 170.0;
/// How far from what scared them people run, m, and how long it is till they're over it, s.
const RUNS: f32 = 60.0;
const CALMS: f32 = 40.0;

struct Passer {
    id: Option<PuppetId>,
    /// What moves them once they've been woken.
    folk: Option<Folk>,
    /// Which of `ROUND` they're going to next, and which way round.
    next: usize,
    onward: bool,
    lane: usize,
    pace: f32,
    /// Whose side they're at, if they're out with somebody.
    with: Option<usize>,
    /// Where they stand and what they face, if they aren't going anywhere.
    stands: Option<(Vec3, Vec3)>,
    /// When they next stop at a window, and till when they're at one.
    stops: f32,
    till: f32,
    /// When it'll have sunk in that something's wrong, and where that is.
    fright: Option<(f32, Vec3)>,
}

pub struct Passers {
    all: Vec<Passer>,
    /// The way they go round, as `ROUND`.
    way: Vec<(f32, f32, f32)>,
    /// Which lanes are clear from each place on that to the one after it, a bit for each, once somebody's been near enough for whatever
    /// stands there to be there (see `glengine::Square`).
    clear: Vec<Option<u8>>,
    rng: Rng,
    learnt: u64,
    frame: u32,
}

/// Everybody out in the town, by the way they go round.
pub fn build(ctx: &mut Context) -> Vec<Passers> {
    let mut town = Passers::new(ROUND.to_vec(), 1888);
    town.fill(ctx, WALKING, IN_TWOS, &[]);
    for (x, z, count) in TALKING {
        let middle = Vec3::new(x, surface(x, z), z);
        for k in 0..count {
            let out = Quat::from_rotation_y(0.7 + k as f32 * std::f32::consts::TAU / count as f32) * Vec3::Z;
            let at = middle + out * 0.62;
            let mut one = town.somebody(ctx, at, -out, None);
            one.stands = Some((at, -out));
            town.all.push(one);
        }
    }
    let mut all = vec![town];
    if super::outside::town::on() {
        // the same people as in the High Street, half a mile off: nobody's meshes are made twice
        let like: Vec<Person> = all[0].all.iter().filter_map(|p| Some(ctx.puppet(p.id?)?.person.clone())).collect();
        let mut out = Passers::new(super::outside::town::hagley_road(), 1935);
        out.fill(ctx, WALKING_OUT, OUT_IN_TWOS, &like);
        all.push(out);
    }
    println!("out in the town: {} of them", all.iter().map(|passers| passers.all.len()).sum::<usize>());
    all
}

impl Passers {
    fn new(way: Vec<(f32, f32, f32)>, seed: u64) -> Passers {
        Passers { all: Vec::new(), clear: vec![None; way.len()], way, rng: Rng::new(seed), learnt: 0, frame: 0 }
    }

    /// Sets so many off round it, some with somebody else, and each `like` one of those if there are any.
    fn fill(&mut self, ctx: &mut Context, walking: usize, in_twos: usize, like: &[Person]) {
        let count = self.way.len();
        for k in 0..walking {
            let next = (k * count + self.rng.next_u64() as usize % 40) / walking % count;
            let onward = k % 2 == 0;
            // on the left, as people here do
            let lane = self.rng.next_u64() as usize % 4 + if onward { 0 } else { LANES - 4 };
            let at = self.spot(next, lane);
            let facing = self.along(next) * if onward { 1.0 } else { -1.0 };
            let mut one = self.somebody(ctx, at, facing, like.get(2 * k));
            (one.next, one.onward, one.lane) = (next, onward, lane);
            let pace = one.pace;
            self.all.push(one);
            if k < in_twos {
                let mut other = self.somebody(ctx, at - facing * 0.9, facing, like.get(2 * k + 1));
                (other.next, other.onward, other.lane, other.pace, other.with) = (next, onward, lane, pace, Some(self.all.len() - 1));
                self.all.push(other);
            }
        }
    }

    /// The way it goes at the `k`th place on it, level.
    fn along(&self, k: usize) -> Vec3 {
        let at = |k: usize| Vec3::new(self.way[k].0, 0.0, self.way[k].1);
        (at((k + 1) % self.way.len()) - at(leg_before(k, self.way.len()))).normalize()
    }

    /// Where a lane is at the `k`th, on the ground. The first's nearest the shops.
    fn spot(&self, k: usize, lane: usize) -> Vec3 {
        let (x, z, half) = self.way[k];
        let off = (1.0 - 2.0 * lane as f32 / (LANES - 1) as f32) * (half - OFF).max(0.0);
        let at = Vec3::new(x, 0.0, z) + Vec3::Y.cross(self.along(k)) * -off;
        at.with_y(super::outside::town::lie(Vec2::new(at.x, at.z)))
    }

    /// Looks over the nearest stretch that hasn't been yet for benches, bins, lamps and what shops have put out: nobody walks where
    /// there's any of it.
    fn look_over(&mut self, ctx: &Context) {
        const NEAR: f32 = 90.0;
        let away = |k: usize| Vec2::new(self.way[k].0 - ctx.camera.position.x, self.way[k].1 - ctx.camera.position.z).length();
        let Some(k) = (0..self.way.len()).filter(|&k| self.clear[k].is_none() && away(k) < NEAR).min_by(|&a, &b| away(a).total_cmp(&away(b))) else { return };
        let blocked = |from: Vec3, to: Vec3| {
            let (way, far) = ((to - from).normalize(), to.distance(from));
            let beside = way.cross(Vec3::Y) * 0.26;
            [beside, Vec3::ZERO, -beside].into_iter().any(|off| {
                [0.35, 1.1, 1.6].into_iter().any(|up| ctx.world.raycast_filtered(from + off + Vec3::Y * up, way, far, |_, b| b.kind == BodyKind::Static).is_some())
            })
        };
        let next = (k + 1) % self.way.len();
        self.clear[k] = Some((0..LANES).filter(|&l| !blocked(self.spot(k, l), self.spot(next, l))).fold(0, |all, l| all | 1 << l));
    }

    fn somebody(&mut self, ctx: &mut Context, at: Vec3, facing: Vec3, like: Option<&Person>) -> Passer {
        let who = like.cloned().unwrap_or_else(|| people::passer(&mut self.rng));
        let slow = if who.age > 65.0 { 0.78 } else { 1.0 };
        Passer {
            id: Some(ctx.spawn_puppet(who, at, facing.x.atan2(facing.z))),
            folk: None,
            next: 0,
            onward: true,
            lane: 0,
            pace: self.rng.range(1.05, 1.5) * slow,
            with: None,
            stands: None,
            stops: ctx.time + self.rng.range(5.0, 90.0),
            till: 0.0,
            fright: None,
        }
    }

    /// Who ought to be on their way now, by their place among everybody, and how.
    pub fn busy(&self, ctx: &Context) -> Vec<(usize, Observer, String)> {
        let now = ctx.time;
        self.all.iter().enumerate().filter_map(|(k, p)| {
            if let Some(folk) = &p.folk {
                return ctx.is_up_and_about(folk).then(|| (k, Observer::Human(folk.human()), format!("passer {:?}", folk.mood)));
            }
            let puppet = ctx.puppet(p.id?)?;
            let scared = p.fright.is_some_and(|f| now > f.0 && puppet.at().distance(f.1) < RUNS);
            let going = scared || p.fright.is_none() && p.stands.is_none() && p.with.is_none() && now > p.till;
            (going && puppet.at().distance(ctx.camera.position) < FAR).then(|| (k, Observer::Puppet(p.id.unwrap()), if scared { "passer running" } else { "passer walking" }.into()))
        }).collect()
    }

    /// The clear lane nearest the one somebody keeps to, on the way from the `k`th place to the next.
    fn lane_at(&self, k: usize, lane: usize) -> usize {
        (0..LANES).filter(|l| self.clear[k].unwrap_or(u8::MAX) >> l & 1 == 1).min_by_key(|l| l.abs_diff(lane)).unwrap_or(lane)
    }

    /// `player` is which of the context's people is being played.
    pub fn update(&mut self, ctx: &mut Context, dt: f32, player: Option<usize>) {
        self.frame = self.frame.wrapping_add(1);
        self.listen(ctx);
        self.look_over(ctx);
        let hips = |ctx: &Context, h: usize| Some(ctx.world.body(ctx.objects.get(*ctx.humans.get(h)?.parts.first()?)?.body?)?.position);
        let mut places: Vec<Option<(Vec3, Vec3)>> = self.all.iter()
            .map(|p| match &p.folk {
                Some(folk) => folk.position(ctx).map(|at| (at, Vec3::ZERO)),
                None => ctx.puppet(p.id?).map(|p| (p.at(), p.velocity())),
            })
            .collect();
        places.push(player.and_then(|h| hips(ctx, h)).map(|at| (at - Vec3::Y * 0.9, Vec3::ZERO)));
        for k in 0..self.all.len() {
            let woken = self.all[k].id.filter(|&id| ctx.puppet(id).is_none()).and_then(|id| ctx.woken(id));
            if let Some(h) = woken {
                let folk = Folk::new(ctx, h, 900 + k as u64);
                (self.all[k].id, self.all[k].folk) = (None, Some(folk));
            }
            let Some((at, _)) = places[k] else { continue };
            if self.all[k].folk.is_some() {
                self.drive(ctx, k, at, dt);
            } else if at.distance(ctx.camera.position) < FAR {
                self.walk(ctx, k, at, &places);
            } else if let Some(puppet) = self.all[k].id.and_then(|id| ctx.puppet_mut(id)) {
                puppet.walk = Vec3::ZERO;
            }
        }
    }

    /// Takes in what they've come to know since last time, and has whoever sees somebody run do the same.
    fn listen(&mut self, ctx: &mut Context) {
        let now = ctx.time;
        for news in ctx.news(self.learnt) {
            self.learnt = news.number;
            let who = |p: &Passer| match news.who {
                Observer::Puppet(id) => p.id == Some(id),
                Observer::Human(h) => p.folk.as_ref().is_some_and(|f| f.human() == h),
            };
            // a thump or a cry isn't anything to run from
            if matches!(news.learnt, Learnt::Heard { bang: false }) {
                continue;
            }
            if let Some(one) = self.all.iter_mut().find(|p| who(p)) {
                if one.fright.is_none() {
                    one.fright = Some((now + self.rng.range(0.2, 0.9), news.at));
                }
            }
        }
        if !self.frame.is_multiple_of(20) {
            return;
        }
        let place = |p: &Passer| p.id.and_then(|id| ctx.puppet(id)).map(|p| (p.at(), p.ahead()));
        let running: Vec<(Vec3, Vec3)> = self.all.iter().filter_map(|p| Some((place(p)?.0, p.fright.filter(|f| now > f.0)?.1))).collect();
        for one in self.all.iter_mut() {
            if one.fright.is_some_and(|f| now > f.0 + CALMS) {
                one.fright = None;
            }
            let Some((at, ahead)) = place(one).filter(|_| one.fright.is_none()) else { continue };
            let seen = running.iter().find(|(p, from)| p.distance(at) < 9.0 && (*p - at).dot(ahead) > 0.0 && from.distance(at) < RUNS);
            one.fright = seen.map(|&(_, from)| (now + self.rng.range(0.4, 1.5), from));
        }
    }

    /// Which way they have to go to get on round, from `at`.
    fn way(&mut self, k: usize, at: Vec3) -> Vec3 {
        let count = self.way.len();
        let (next, onward, lane) = (self.all[k].next, self.all[k].onward, self.all[k].lane);
        let leg = if onward { (next + count - 1) % count } else { next };
        let to = (self.spot(next, self.lane_at(leg, lane)) - at).with_y(0.0);
        if to.length() < 0.7 {
            self.all[k].next = if onward { (next + 1) % count } else { leg_before(next, count) };
        }
        to.normalize_or_zero()
    }

    /// Which way the shops are from somebody on their way, and how much nearer to them there's room to go, m.
    fn beside(&self, k: usize, at: Vec3) -> (Vec3, f32) {
        let (next, onward) = (self.all[k].next, self.all[k].onward);
        let from = if onward { leg_before(next, self.way.len()) } else { next };
        let ((ax, az, a), (bx, bz, b)) = (self.way[from], self.way[(from + 1) % self.way.len()]);
        let (start, on) = (Vec3::new(ax, 0.0, az), Vec3::new(bx - ax, 0.0, bz - az));
        let off = at.with_y(0.0) - start;
        let share = (off.dot(on) / on.length_squared()).clamp(0.0, 1.0);
        let shops = -Vec3::Y.cross(on.normalize());
        (shops, a + (b - a) * share - OFF - off.dot(shops))
    }

    /// Turns them the way that takes them from it, and says whether they're far enough off.
    fn flee(&mut self, k: usize, at: Vec3, from: Vec3) -> bool {
        let (ahead, count) = (self.along(self.all[k].next), self.way.len());
        let one = &mut self.all[k];
        let ahead = ahead * if one.onward { 1.0 } else { -1.0 };
        if ahead.dot(at - from) < 0.0 && at.distance(from) < RUNS * 0.8 {
            one.onward = !one.onward;
            one.next = if one.onward { (one.next + 1) % count } else { leg_before(one.next, count) };
        }
        at.distance(from) > RUNS
    }

    /// One who's a puppet, for a frame.
    fn walk(&mut self, ctx: &mut Context, k: usize, at: Vec3, places: &[Option<(Vec3, Vec3)>]) {
        let now = ctx.time;
        let Some(ahead) = self.all[k].id.and_then(|id| ctx.puppet(id)).map(|p| p.ahead()) else { return };
        // somewhere different to look every few seconds
        let turn = (now * 0.35 + k as f32 * 5.17) as u32;
        let some = |n: u32| (turn.wrapping_mul(2_654_435_761).wrapping_add(n.wrapping_mul(0x9E37_79B1)) >> 16) as f32 / 65536.0;
        let (mut going, mut face, mut look, mut hands) = (Vec3::ZERO, None, None, [None; 2]);
        let scared = self.all[k].fright.filter(|f| now > f.0).map(|f| f.1);
        let friend = self.all[k].with.filter(|&w| scared.is_none() && self.all[w].id.is_some()).and_then(|w| Some((w, places[w]?)));
        if let Some((w, _)) = friend {
            (self.all[k].next, self.all[k].onward) = (self.all[w].next, self.all[w].onward);
        }
        let shops = -Vec3::Y.cross(self.along(self.all[k].next));
        if let Some(from) = scared {
            if self.flee(k, at, from) {
                look = Some(from + Vec3::Y);
                face = Some((from - at).with_y(0.0));
            } else {
                going = self.way(k, at) * self.all[k].pace * 2.6;
            }
        } else if let Some((spot, facing)) = self.all[k].stands {
            let off = (spot - at).with_y(0.0);
            if off.length() > 0.3 {
                going = off.clamp_length_max(0.9);
            } else {
                face = Some(facing);
                look = Some(at + facing * 1.2 + facing.cross(Vec3::Y) * (some(1) - 0.5) * 1.4 + Vec3::Y * 1.55);
                // a hand going now and then as they talk
                let wave = (now * 3.1 + k as f32).sin() * 0.06;
                hands[k % 2] = (some(2) < 0.35).then(|| Hold::new(k % 2, Vec3::new([0.2, -0.2][k % 2], 1.08 + wave, 0.32), Vec3::new(0.0, 0.3, 1.0), Vec3::Y, 0.25));
            }
        } else if let Some((w, (theirs, moving))) = friend {
            // beside whoever they're with, on the side there's more room, or behind them where there isn't any
            let way = moving.try_normalize().unwrap_or(ahead);
            let room = self.beside(w, theirs).1;
            let wide = self.way[self.all[w].next].2 > 1.05;
            let beside = theirs + if !wide { way * -0.9 } else { shops * if room > 0.68 { 0.68 } else { -0.68 } };
            let off = (beside - at).with_y(0.0);
            going = (moving + off * 1.6).clamp_length_max(self.all[k].pace + 0.7);
            if going.length() < 0.15 {
                (going, face) = (Vec3::ZERO, Some(shops));
            }
            look = (some(3) < 0.5).then_some(theirs + Vec3::Y * 1.6);
        } else if now < self.all[k].till {
            face = Some(shops);
            look = Some(at + shops * 1.8 + shops.cross(Vec3::Y) * (some(4) - 0.5) * 2.4 + Vec3::Y * (0.8 + 0.9 * some(5)));
        } else {
            if now > self.all[k].stops {
                // only where there's a shop to look in at, and not in the road
                let by_shops = self.all[k].next < 62;
                self.all[k].till = if by_shops { now + self.rng.range(4.0, 13.0) } else { 0.0 };
                self.all[k].stops = now + self.rng.range(35.0, 120.0);
            }
            going = self.way(k, at) * self.all[k].pace;
            look = Some(at + ahead * 4.0 + shops * (some(6) - 0.35) * 5.0 + Vec3::Y * (1.2 + 0.5 * some(7)));
        }
        if let Some(way) = going.try_normalize() {
            // round whoever's coming, on the left, and slower behind anybody there's no getting round
            let (left, reach) = (Vec3::Y.cross(way), 1.6 + 0.6 * going.length());
            let (mut aside, mut slow) = (0.0f32, 1.0f32);
            for &(other, moving) in places.iter().enumerate().filter(|(o, _)| *o != k && friend.is_none_or(|f| f.0 != *o) && self.all.get(*o).is_none_or(|p| p.with != Some(k))).filter_map(|(_, p)| p.as_ref()) {
                let off = other - at;
                let (on, side) = (off.dot(way), off.dot(left));
                if on < 0.0 || on > reach || side.abs() > 0.62 {
                    continue;
                }
                aside += if side > 0.1 { on / reach - 1.0 } else { 1.0 - on / reach };
                if on < 0.7 {
                    slow = slow.min((moving.dot(way) / going.length()).clamp(0.15, 1.0));
                }
            }
            going = (way + left * aside.clamp(-1.0, 1.0) * 0.7).normalize() * going.length() * slow;
            // never into a window to get past
            let (shops, room) = self.beside(k, at);
            going -= shops * going.dot(shops).max(0.0) * (1.0 - (room / 0.3).clamp(0.0, 1.0));
        }
        if let Some(puppet) = self.all[k].id.and_then(|id| ctx.puppet_mut(id)) {
            (puppet.walk, puppet.face, puppet.look, puppet.hands) = (going, face, look, hands);
        }
    }

    /// One who's been woken: `Folk` has them fight, flee or nurse what they've got, and this knows the way round.
    fn drive(&mut self, ctx: &mut Context, k: usize, at: Vec3, dt: f32) {
        let from = self.all[k].fright.map_or(at - Vec3::X, |f| f.1);
        let far = self.flee(k, at, from);
        let way = if far { Vec3::ZERO } else { self.way(k, at) };
        let pace = if self.all[k].fright.is_some() { 2.6 } else { self.all[k].pace };
        let Some(folk) = self.all[k].folk.as_mut() else { return };
        let h = folk.human();
        folk.update(ctx, way * pace, dt);
        let up = ctx.humans[h].vitals.alive && ctx.humans[h].vitals.conscious;
        if !up {
            return;
        }
        if at.distance(ctx.camera.position) > FAR {
            // got clean away
            retire(ctx, h);
            self.all[k].folk = None;
        } else if self.frame.wrapping_add(k as u32).is_multiple_of(45) {
            // with nothing the matter they needn't be a body any more
            if let Some(id) = ctx.rest(h) {
                (self.all[k].folk, self.all[k].id) = (None, Some(id));
            }
        }
    }
}

fn leg_before(k: usize, count: usize) -> usize {
    (k + count - 1) % count
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everybody's way is on the ground, goes on without doubling back, and crosses no more than a road at a time.
    #[test]
    fn the_way_round_the_town_goes_on() {
        let ways = [Passers::new(ROUND.to_vec(), 1), Passers::new(crate::shop::outside::town::hagley_road(), 1)];
        for (way, k) in ways.iter().flat_map(|way| (0..way.way.len()).map(move |k| (way, k))) {
            let next = (k + 1) % way.way.len();
            for lane in 0..LANES {
                let (a, b) = (way.spot(k, lane), way.spot(next, lane));
                let far = Vec2::new(b.x - a.x, b.z - a.z).length();
                assert!((2.0..17.0).contains(&far), "{far} m from {k} to {next} in lane {lane}");
                assert!((b.y - a.y).abs() < 0.12 * far, "{} m up in {far} m from {k} to {next}", b.y - a.y);
            }
        }
    }
}
