//! Who's about in Oldswinford: the staff and customers of the Tesco Express and the Cross, all of them grown up. They're there from when somebody
//! comes near enough to see them till they've gone again, as the squares they stand in are, and whoever's been hurt or killed isn't
//! there the next time. How many there are and who is a guess.

use super::people;
use glengine::glam::{Vec2, Vec3};
use glengine::physics::{BodyKind, Rng};
use glengine::{retire, Context, Folk, Ground, Hold, Learnt, Observer, PuppetId, Seat};
use std::collections::VecDeque;

/// How near somewhere the camera is when its people come and how far when they've gone, m: inside what the squares do.
const COMES: f32 = 105.0;
const GOES: f32 = 165.0;
/// How long it is till they're over a fright, s.
const CALMS: f32 = 40.0;

/// What somebody's doing there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    /// Behind a counter, seeing to whoever's across it.
    Serves,
    /// Putting out what's come in, a shelf at a time.
    Fills,
    /// Going from shelf to shelf.
    Shops,
    /// At a till or a machine.
    Pays,
    Waits,
    /// Filling up a car.
    Fuels,
    /// Behind a bar, with a hand to a pump now and then.
    Pulls,
    /// On a seat this high, with a drink.
    Sits(f32),
    /// Stood with one in their hand.
    Drinks,
}

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub does: Does,
    pub at: Vec3,
    pub facing: Vec3,
}

/// Somewhere there are people.
pub struct Place {
    pub middle: Vec3,
    /// The floor they walk about on: two corners of it on the map, and how high it is.
    pub low: Vec2,
    pub high: Vec2,
    pub floor: f32,
    pub parts: Vec<Part>,
    /// Where to stand to get at each shelf, and which way that is.
    pub shelves: Vec<(Vec3, Vec3)>,
    /// The way they run if it comes to that, from just outside the door.
    pub out: Vec<Vec3>,
}

struct Local {
    place: usize,
    part: Part,
    seed: u64,
    id: Option<PuppetId>,
    /// What moves them once they've been woken.
    folk: Option<Folk>,
    /// Where they're going, corner by corner, and where they are or will be stood and facing.
    way: VecDeque<Vec3>,
    spot: (Vec3, Vec3),
    /// When they've done what they're doing there.
    till: f32,
    /// When it'll have sunk in that something's wrong, and where that is.
    fright: Option<(f32, Vec3)>,
    /// How far along the way out they've got.
    fled: usize,
    lost: bool,
}

pub struct Locals {
    places: Vec<Place>,
    /// Where there's room to walk in each, while there's anybody there.
    ways: Vec<Option<Ground>>,
    all: Vec<Local>,
    rng: Rng,
    learnt: u64,
    frame: u32,
}

impl Locals {
    pub fn new(places: Vec<Place>) -> Locals {
        let mut all = Vec::new();
        for (place, here) in places.iter().enumerate() {
            for part in &here.parts {
                let seed = 0x05_1D + 977 * all.len() as u64;
                all.push(Local { place, part: *part, seed, id: None, folk: None, way: VecDeque::new(), spot: (part.at, part.facing), till: 0.0, fright: None, fled: 0, lost: false });
            }
        }
        Locals { ways: places.iter().map(|_| None).collect(), places, all, rng: Rng::new(0x01D5), learnt: 0, frame: 0 }
    }

    /// `player` is which of the context's people is being played.
    pub fn update(&mut self, ctx: &mut Context, dt: f32, player: Option<usize>) {
        for place in 0..self.places.len() {
            self.come_and_go(ctx, place);
        }
        if self.ways.iter().all(Option::is_none) {
            return;
        }
        self.frame = self.frame.wrapping_add(1);
        self.listen(ctx);
        let hips = |ctx: &Context, h: usize| Some(ctx.world.body(ctx.objects.get(*ctx.humans.get(h)?.parts.first()?)?.body?)?.position - Vec3::Y * 0.9);
        let mut places: Vec<Option<Vec3>> = self.all.iter().map(|one| match &one.folk {
            Some(folk) => folk.position(ctx),
            None => ctx.puppet(one.id?).map(|p| p.at()),
        }).collect();
        places.push(player.and_then(|h| hips(ctx, h)));
        for k in 0..self.all.len() {
            let woken = self.all[k].id.filter(|&id| ctx.puppet(id).is_none()).and_then(|id| ctx.woken(id));
            if let Some(h) = woken {
                let folk = Folk::new(ctx, h, 1700 + k as u64);
                (self.all[k].id, self.all[k].folk) = (None, Some(folk));
            }
            let Some(at) = places[k] else { continue };
            if self.all[k].folk.is_some() {
                self.drive(ctx, k, at, dt);
            } else {
                self.act(ctx, k, at, &places);
            }
        }
    }

    /// Has a place's people be there once it's near and its floor's there to stand on, one a frame, and not once it's far.
    fn come_and_go(&mut self, ctx: &mut Context, k: usize) {
        let place = &self.places[k];
        let away = ctx.camera.position.distance(place.middle);
        if self.ways[k].is_none() {
            let at = place.parts[0].at + Vec3::Y * 0.5;
            let floored = |ctx: &Context| ctx.world.raycast_filtered(at, Vec3::NEG_Y, 0.8, |_, b| b.kind == BodyKind::Static).is_some_and(|hit| (hit.point.y - place.floor).abs() < 0.1);
            if away < COMES && floored(ctx) {
                self.ways[k] = Some(Ground::new(ctx, place.low, place.high, place.floor));
            }
            return;
        }
        if away > GOES {
            self.ways[k] = None;
            for one in self.all.iter_mut().filter(|one| one.place == k) {
                if let Some(id) = one.id.take() {
                    ctx.remove_puppet(id);
                }
                if let Some(folk) = one.folk.take() {
                    let h = folk.human();
                    let up = ctx.humans[h].vitals.alive && ctx.humans[h].vitals.conscious;
                    one.lost = true;
                    if up {
                        retire(ctx, h);
                    }
                }
                (one.fright, one.fled, one.way, one.spot, one.till) = (None, 0, VecDeque::new(), (one.part.at, one.part.facing), 0.0);
            }
            return;
        }
        if let Some(one) = self.all.iter_mut().find(|one| one.place == k && !one.lost && one.id.is_none() && one.folk.is_none()) {
            let mut rng = Rng::new(one.seed);
            let who = match one.part.does {
                Does::Serves | Does::Fills => people::shop_staff(&mut rng),
                Does::Pulls => people::bar_staff(&mut rng),
                _ => people::passer(&mut rng),
            };
            let (at, facing) = one.spot;
            one.id = Some(ctx.spawn_puppet(who, at, facing.x.atan2(facing.z)));
            one.till = ctx.time + rng.range(1.0, 9.0);
        }
    }

    /// Takes in what they've come to know since last time.
    fn listen(&mut self, ctx: &mut Context) {
        let now = ctx.time;
        for news in ctx.news(self.learnt) {
            self.learnt = news.number;
            // a thump or a cry isn't anything to run from
            if matches!(news.learnt, Learnt::Heard { bang: false }) {
                continue;
            }
            let who = |one: &Local| match news.who {
                Observer::Puppet(id) => one.id == Some(id),
                Observer::Human(h) => one.folk.as_ref().is_some_and(|f| f.human() == h),
            };
            if let Some(one) = self.all.iter_mut().find(|one| who(one) && one.fright.is_none()) {
                one.fright = Some((now + self.rng.range(0.2, 0.9), news.at));
                one.way.clear();
            }
        }
    }

    /// The next step on the way out for somebody who's had a fright, or nothing once they've got to the end of it.
    fn flee(&mut self, k: usize, at: Vec3) -> Option<Vec3> {
        let one = &mut self.all[k];
        let out = &self.places[one.place].out;
        if one.fled == 0 && one.way.is_empty() && at.distance(out[0]) > 1.0 {
            let way = self.ways[one.place].as_mut().and_then(|ways| ways.way(at, out[0]));
            one.way = way.unwrap_or_else(|| vec![out[0]]).into();
        }
        while one.way.front().is_some_and(|next| (*next - at).with_y(0.0).length() < 0.5) {
            one.way.pop_front();
        }
        if let Some(next) = one.way.front() {
            return Some((*next - at).with_y(0.0).normalize_or_zero());
        }
        while one.fled < out.len() && (out[one.fled] - at).with_y(0.0).length() < 1.2 {
            one.fled += 1;
        }
        out.get(one.fled).map(|next| (*next - at).with_y(0.0).normalize_or_zero())
    }

    /// Over it, and on their way back to where they were.
    fn go_back(&mut self, k: usize, at: Vec3) {
        let one = &mut self.all[k];
        let out = &self.places[one.place].out;
        let mut way: Vec<Vec3> = out[..one.fled].iter().rev().copied().collect();
        let from = way.last().copied().unwrap_or(at);
        if let Some(on) = self.ways[one.place].as_mut().and_then(|ways| ways.way(from, one.part.at)) {
            way.extend(on);
        }
        (one.way, one.fled, one.fright, one.spot, one.till) = (way.into(), 0, None, (one.part.at, one.part.facing), 0.0);
    }

    /// One who's a puppet, for a frame.
    fn act(&mut self, ctx: &mut Context, k: usize, at: Vec3, places: &[Option<Vec3>]) {
        let now = ctx.time;
        let Some(ahead) = self.all[k].id.and_then(|id| ctx.puppet(id)).map(|p| p.ahead()) else { return };
        let (mut walk, mut face, mut look, mut hands, mut seat) = (Vec3::ZERO, None, None, [None; 2], None);
        // somewhere different to look every few seconds
        let turn = (now * 0.4 + k as f32 * 6.13) as u32;
        let some = |n: u32| (turn.wrapping_mul(2_654_435_761).wrapping_add(n.wrapping_mul(0x9E37_79B1)) >> 16) as f32 / 65536.0;
        if let Some((_, from)) = self.all[k].fright.filter(|f| now > f.0) {
            match self.flee(k, at) {
                Some(way) => walk = way * 3.1,
                None => {
                    (face, look) = (Some((from - at).with_y(0.0)), Some(from + Vec3::Y));
                    if self.all[k].fright.is_some_and(|f| now > f.0 + CALMS) {
                        self.go_back(k, at);
                    }
                }
            }
        } else if let Some(&next) = self.all[k].way.front() {
            let to = (next - at).with_y(0.0);
            let last = self.all[k].way.len() == 1;
            if to.length() < if last { 0.14 } else { 0.45 } {
                self.all[k].way.pop_front();
                self.all[k].till = now + self.rng.range(4.0, 12.0) * if self.all[k].part.does == Does::Fills { 3.0 } else { 1.0 };
            }
            walk = to.normalize_or_zero() * 1.15 * if last { (to.length() * 1.6).clamp(0.25, 1.0) } else { 1.0 };
            look = Some(at + ahead * 3.0 + ahead.cross(Vec3::Y) * (some(1) - 0.5) * 3.0 + Vec3::Y * (1.1 + 0.5 * some(2)));
        } else {
            let (spot, facing) = self.all[k].spot;
            let off = (spot - at).with_y(0.0);
            if off.length() > 0.25 {
                walk = off.clamp_length_max(0.8);
            } else {
                face = Some(facing);
            }
            let side = facing.cross(Vec3::Y);
            let hold = |hand: usize, x: f32, y: f32, z: f32| Some(Hold::new(hand, Vec3::new(x, y, z), Vec3::Z, Vec3::NEG_Y, 0.45));
            match self.all[k].part.does {
                Does::Serves => {
                    // over the scanner and into a bag, if there's anybody to serve
                    let served = places.iter().enumerate().any(|(o, p)| o != k && p.is_some_and(|p| (p - at).dot(facing) > 0.8 && p.distance(at) < 2.2));
                    look = Some(at + facing * 1.6 + side * (some(3) - 0.5) * 2.0 + Vec3::Y * if served { 1.2 } else { 1.5 });
                    if served {
                        let along = (now * 0.5).fract();
                        hands[(along > 0.5) as usize] = hold((along > 0.5) as usize, 0.3 - 0.6 * along, 1.06 + 0.05 * (along * 6.3).sin(), 0.42);
                    }
                }
                Does::Pays => {
                    look = Some(at + facing * 0.7 + Vec3::Y * 1.15);
                    hands[1] = (some(4) < 0.6).then(|| hold(1, -0.14, 1.08, 0.42)).flatten();
                }
                Does::Fuels => {
                    look = Some(at + facing * 0.8 + side * (some(5) - 0.3) + Vec3::Y * (0.8 + 0.5 * some(6)));
                    hands[1] = hold(1, -0.12, 0.86, 0.4);
                }
                Does::Pulls => {
                    look = Some(at + facing * 1.6 + side * (some(3) - 0.5) * 2.4 + Vec3::Y * (1.1 + 0.4 * some(4)));
                    if some(5) < 0.5 {
                        hands[1] = hold(1, -0.12, 1.24 - 0.14 * (now * 1.7).sin().max(0.0), 0.42);
                        hands[0] = hold(0, 0.12, 1.02, 0.36);
                    }
                }
                Does::Sits(high) => {
                    // a glass to their mouth now and then, and back to the table
                    let lifts = ((now * 0.23 + k as f32 * 0.37).fract() * 9.0 - 7.5).clamp(0.0, 1.0);
                    seat = (off.length() < 0.25).then_some(Seat(high));
                    look = Some(at + facing * 1.5 + side * (some(6) - 0.5) * 1.8 + Vec3::Y * (high + 0.25 + 0.45 * some(7)));
                    hands[0] = hold(0, 0.13 - 0.08 * lifts, high + 0.33 + 0.34 * lifts, 0.36 - 0.16 * lifts);
                }
                Does::Drinks => {
                    look = Some(at + facing * 1.8 + side * (some(6) - 0.5) * 2.6 + Vec3::Y * (1.1 + 0.5 * some(7)));
                    hands[1] = hold(1, -0.14, 1.12, 0.3);
                }
                Does::Waits => look = Some(at + facing * 2.0 + side * (some(7) - 0.5) * 2.4 + Vec3::Y * (1.0 + 0.6 * some(8))),
                Does::Shops | Does::Fills => {
                    let height = 0.5 + 1.1 * some(9);
                    look = Some(at + facing * 0.7 + side * (some(10) - 0.5) * 0.9 + Vec3::Y * height);
                    let fills = self.all[k].part.does == Does::Fills;
                    let reaches = (now * 1.3 + k as f32).sin();
                    if fills || some(11) < 0.4 {
                        hands[0] = hold(0, 0.12, height.clamp(0.75, 1.45), 0.34 + 0.1 * reaches);
                    }
                    if fills {
                        hands[1] = hold(1, -0.14, height.clamp(0.75, 1.45) - 0.05, 0.34 - 0.1 * reaches);
                    }
                    if now > self.all[k].till {
                        self.on_to_another(k, at);
                    }
                }
            }
        }
        if let Some(way) = walk.try_normalize() {
            walk = round(k, at, way, walk.length(), places);
        }
        if let Some(puppet) = self.all[k].id.and_then(|id| ctx.puppet_mut(id)) {
            (puppet.walk, puppet.face, puppet.look, puppet.hands, puppet.seat) = (walk, face, look, hands, seat);
        }
    }

    /// Picks another shelf and the way to it, one nobody else is at.
    fn on_to_another(&mut self, k: usize, at: Vec3) {
        let shelves = &self.places[self.all[k].place].shelves;
        let Some(&(spot, facing)) = shelves.get((self.rng.f32() * shelves.len() as f32) as usize) else { return };
        self.all[k].till = f32::MAX;
        let taken = self.all.iter().enumerate().any(|(o, one)| o != k && one.id.is_some() && one.spot.0.distance(spot) < 1.0);
        let way = if taken { None } else { self.ways[self.all[k].place].as_mut().and_then(|ways| ways.way(at, spot)) };
        match way {
            Some(way) => (self.all[k].way, self.all[k].spot) = (way.into(), (spot, facing)),
            // somewhere else in a moment
            None => self.all[k].till = 0.0,
        }
    }

    /// One who's been woken: `Folk` has them fight, flee or nurse what they've got, and this knows the way out.
    fn drive(&mut self, ctx: &mut Context, k: usize, at: Vec3, dt: f32) {
        let scared = self.all[k].fright.is_some();
        let way = if scared { self.flee(k, at) } else { None }.unwrap_or(Vec3::ZERO);
        let Some(folk) = self.all[k].folk.as_mut() else { return };
        let h = folk.human();
        folk.update(ctx, way * 2.6, dt);
        if ctx.humans[h].vitals.alive && ctx.humans[h].vitals.conscious && self.frame.wrapping_add(k as u32).is_multiple_of(45) {
            // with nothing the matter they needn't be a body any more
            if let Some(id) = ctx.rest(h) {
                (self.all[k].folk, self.all[k].id) = (None, Some(id));
            }
        }
    }
}

/// `way` turned to go round whoever's in it, on the left as people here do, and slowed behind them if there's no getting round.
fn round(k: usize, at: Vec3, way: Vec3, pace: f32, places: &[Option<Vec3>]) -> Vec3 {
    let (left, reach) = (Vec3::Y.cross(way), 1.2 + 0.4 * pace);
    let (mut aside, mut slow) = (0.0f32, 1.0f32);
    for other in places.iter().enumerate().filter(|(o, _)| *o != k).filter_map(|(_, p)| *p) {
        let off = other - at;
        let (on, side) = (off.dot(way), off.dot(left));
        if on < 0.0 || on > reach || side.abs() > 0.6 {
            continue;
        }
        aside += if side > 0.1 { on / reach - 1.0 } else { 1.0 - on / reach };
        if on < 0.6 {
            slow = 0.4;
        }
    }
    (way + left * aside.clamp(-1.0, 1.0) * 0.8).normalize() * pace * slow
}
