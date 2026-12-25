//! `--brawl <dir>`: the same unarmed blow for three people, with ten seconds to see what they do. `--parade <dir>`:
//! six people walking past with something different in hand, and a shot fired.

use crate::CLOTHES;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::render::PointLight;
use glengine::{dress, spawn_human, spawn_item, Context, Folk, Intent, ItemKind, Mood, Player, Strike, Temper, GUNS, HAND_TOOLS};
use std::f32::consts::PI;
use std::path::PathBuf;

const ATTACK: f32 = 1.0;
const PICTURES: [(f32, usize); 6] = [(0.8, 0), (2.0, 0), (2.8, 1), (3.6, 2), (6.0, 0), (9.8, 2)];

struct Pair {
    attacker: Player,
    person: Folk,
    feet: Vec3,
    mood: Mood,
    hit: bool,
    replied: bool,
}

pub struct Brawl {
    dir: Option<PathBuf>,
    origin: Vec3,
    yaw: f32,
    started: f32,
    pairs: Vec<Pair>,
    picture: usize,
    parade: Option<Parade>,
}

#[derive(Default)]
struct Parade {
    people: Strangers,
    shot: bool,
}

/// When `--parade` takes its pictures, s: the walkers pass, the shot goes off at `SHOT`, and what they make of it.
const PARADE_PICTURES: [f32; 5] = [15.0, 18.0, 20.5, 22.5, 26.0];
const SHOT: f32 = 21.0;

impl Brawl {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir: Some(dir), origin: Vec3::ZERO, yaw: 0.0, started: 0.0, pairs: Vec::new(), picture: 0, parade: None }
    }

    pub fn parade(dir: PathBuf) -> Self {
        Self { parade: Some(Parade::default()), ..Self::new(dir) }
    }

    pub fn on_ground(origin: Vec3, yaw: f32, started: f32) -> Self {
        Self { dir: None, origin, yaw, started, pairs: Vec::new(), picture: 0, parade: None }
    }

    /// Returns whether there's more to see.
    pub fn update(&mut self, ctx: &mut Context, dt: f32) -> bool {
        if self.parade.is_some() {
            return self.parade_update(ctx, dt);
        }
        if self.pairs.is_empty() {
            if let Some(dir) = &self.dir {
                if let Err(error) = std::fs::create_dir_all(dir) {
                    eprintln!("{}: {error}", dir.display());
                    return false;
                }
                crate::build_plain(ctx);
            }
            let turn = Quat::from_rotation_y(self.yaw);
            let facing = self.yaw + PI;
            for (i, temper) in [Temper::Bold, Temper::Wary, Temper::Timid].into_iter().enumerate() {
                let across = if self.dir.is_some() { i as f32 * 29.0 } else { (i as f32 - 1.0) * 3.2 };
                let feet = self.origin + turn * Vec3::X * across;
                let human = spawn_human(ctx, feet, facing, 1.75, 74.0);
                dress(ctx, human, &CLOTHES);
                let mut person = Folk::new(ctx, human, i as u64 + 43);
                person.temper = temper;
                let attacker = Player::spawn(ctx, feet - turn * Vec3::Z * 0.59, facing);
                dress(ctx, attacker.human, &CLOTHES);
                ctx.lights.push(PointLight { position: feet + turn * Vec3::new(3.0, 4.0, -2.0), radius: 11.0, color: Vec3::ONE, intensity: 24.0 });
                self.pairs.push(Pair { attacker, person, feet, mood: Mood::Routine, hit: false, replied: false });
                println!("{temper:?}: going about their business");
            }
        }

        let elapsed = ctx.time - self.started;
        for pair in &mut self.pairs {
            let press = !pair.hit && (ATTACK..ATTACK + 1.4).contains(&elapsed);
            let intent = Intent { strike: press.then_some(Strike::Punch), walk: if press && elapsed > ATTACK + 0.4 { Vec2::Y * 0.35 } else { Vec2::ZERO }, ..Default::default() };
            if self.dir.is_some() {
                pair.attacker.update(ctx, intent, dt);
            } else {
                pair.attacker.update_body(ctx, intent, dt);
            }
            pair.person.update(ctx, Vec3::ZERO, dt);
            if !pair.hit && pair.person.opponent() == Some(pair.attacker.human) {
                pair.hit = true;
                println!("{:5.2}s {:?}: struck", elapsed - ATTACK, pair.person.temper);
            }
            let mood = pair.person.mood;
            if mood != pair.mood {
                pair.mood = mood;
                pair.replied |= matches!(mood, Mood::Fighting | Mood::Fleeing | Mood::Cowering | Mood::Surrendering | Mood::Tending);
                println!("{:5.2}s {:?}: {mood:?}", elapsed - ATTACK, pair.person.temper);
            }
        }

        if let Some(dir) = &self.dir {
            let (when, who) = PICTURES[self.picture.min(PICTURES.len() - 1)];
            let pair = &self.pairs[who];
            let at = pair.person.position(ctx).unwrap_or(pair.feet + Vec3::Y);
            crate::look_at(ctx, at + Vec3::new(3.4, 1.3, 2.1), at);
            if self.picture < PICTURES.len() && elapsed >= when {
                ctx.renderer.screenshot(dir.join(format!("brawl_{:02}_{:?}.bmp", self.picture, pair.person.temper)));
                self.picture += 1;
            }
        }
        if elapsed < ATTACK + 10.0 {
            return true;
        }
        for pair in &self.pairs {
            println!("10.00s {:?}: {:?}, attack landed: {}, responded: {}", pair.person.temper, pair.person.mood, pair.hit, pair.replied);
        }
        false
    }
}

impl Brawl {
    fn parade_update(&mut self, ctx: &mut Context, dt: f32) -> bool {
        let (Some(parade), Some(dir)) = (self.parade.as_mut(), self.dir.as_ref()) else { return false };
        if parade.people.people.is_empty() {
            if let Err(error) = std::fs::create_dir_all(dir) {
                eprintln!("{}: {error}", dir.display());
                return false;
            }
            crate::build_plain(ctx);
            let tool = |i: usize| Some(ItemKind::Tool(&HAND_TOOLS[i]));
            let gun = |i: usize| Some(ItemKind::Gun(&GUNS[i]));
            for (i, kind) in [None, tool(1), gun(1), gun(4), tool(4), tool(5)].into_iter().enumerate() {
                let x = (i as f32 - 2.5) * 3.0;
                parade.people.add(ctx, 0.0, [Vec3::new(x, 0.0, -24.0), Vec3::new(x, 0.0, 40.0)], kind, false);
            }
            ctx.lights.push(PointLight { position: Vec3::new(4.0, 6.0, 4.0), radius: 30.0, color: Vec3::ONE, intensity: 40.0 });
        }
        parade.people.update(ctx, dt, None);
        if !parade.shot && ctx.time >= SHOT {
            parade.shot = true;
            ctx.pull_trigger(&GUNS[4], Vec3::new(0.0, 1.5, -30.0), Vec3::NEG_Z, Vec3::ZERO);
        }
        crate::look_at(ctx, Vec3::new(11.0, 1.7, 6.0), Vec3::new(0.0, 1.0, -1.0));
        if let Some(&when) = PARADE_PICTURES.get(self.picture).filter(|&&when| ctx.time >= when) {
            ctx.renderer.screenshot(dir.join(format!("parade_{:02}_{when}s.bmp", self.picture)));
            self.picture += 1;
        }
        let more = self.picture < PARADE_PICTURES.len();
        if !more {
            for stranger in &parade.people.people {
                println!("{:?}: {:?}", stranger.folk.temper, stranger.folk.mood);
            }
        }
        more
    }
}

/// What `Strangers::spawn` hands out, in turn: a blade, a pistol, a rifle, an axe, a mace.
fn weapons() -> [ItemKind; 5] {
    [ItemKind::Tool(&HAND_TOOLS[1]), ItemKind::Gun(&GUNS[1]), ItemKind::Gun(&GUNS[4]), ItemKind::Tool(&HAND_TOOLS[4]), ItemKind::Tool(&HAND_TOOLS[5])]
}

struct Stranger {
    folk: Folk,
    route: [Vec3; 2],
    next: usize,
    hostile: bool,
}

/// Walkers put on the test ground from the panel: armed ones going about their business, and hostile ones
/// who come for the player.
#[derive(Default)]
pub struct Strangers {
    people: Vec<Stranger>,
}

impl Strangers {
    /// Someone at `at` walking four metres either side of it across `facing`, armed, and if `hostile`, after whoever
    /// `update` is told is the player.
    pub fn spawn(&mut self, ctx: &mut Context, at: Vec3, facing: f32, hostile: bool) {
        let across = Quat::from_rotation_y(facing) * Vec3::X * 4.0;
        let kind = weapons()[self.people.len() % weapons().len()];
        self.add(ctx, facing, [at - across, at + across], Some(kind), hostile);
    }

    /// Someone starting at the first end of `route` for the second, with `weapon` if they have one.
    fn add(&mut self, ctx: &mut Context, facing: f32, route: [Vec3; 2], weapon: Option<ItemKind>, hostile: bool) {
        let human = spawn_human(ctx, route[0], facing, 1.75, 75.0);
        dress(ctx, human, &CLOTHES);
        let mut folk = Folk::new(ctx, human, 900 + self.people.len() as u64);
        if let Some(kind) = weapon {
            let item = spawn_item(ctx, kind, route[0] + Vec3::Y * 1.1, Quat::from_rotation_y(facing));
            folk.take(ctx, item);
        }
        if hostile {
            folk.temper = Temper::Bold;
        }
        self.people.push(Stranger { folk, route, next: 1, hostile });
    }

    /// Everyone walks on; the hostile ones have `target` in their sights.
    pub fn update(&mut self, ctx: &mut Context, dt: f32, target: Option<usize>) {
        for stranger in &mut self.people {
            let Some(at) = stranger.folk.position(ctx) else { continue };
            if (stranger.route[stranger.next] - at).with_y(0.0).length() < 1.2 {
                stranger.next = 1 - stranger.next;
            }
            let way = (stranger.route[stranger.next] - at).with_y(0.0).normalize_or_zero();
            if stranger.hostile {
                stranger.folk.hunting = target;
            }
            stranger.folk.update(ctx, way * 0.75, dt);
        }
    }
}
