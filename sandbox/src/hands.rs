//! `--hands <dir> [name part]`: what a person can do with their hands, played through the game's own controls by a script nobody
//! sees, one step a frame: knocked down and up again, a trolley, a box carried and thrown, somebody got hold of and dragged, killed
//! where nobody sees, put in each of the places there are for it, wiped up after, and found. Each scene is somewhere of its own in the shop, with pictures from their eyes and from outside, and prints what came of it.

use crate::panel::Entry;
use crate::shop::plan::{long_run_z, HIDES};
use crate::shop::trolley::Trolley;
use glengine::glam::{Vec2, Vec3};
use glengine::physics::{Body, Shape};
use glengine::render::{Camera, Material};
use glengine::*;
use std::path::PathBuf;
use KeyCode::{KeyF, KeyG, KeyS, KeyV, KeyW, KeyX};

/// Something a scene's about: a thing, part of a person, or a place.
#[derive(Clone, Copy)]
enum Mark {
    Thing(ObjectId),
    Limb(usize, usize),
    Place(Vec3),
}

#[derive(Clone, Copy)]
enum Do {
    Hold(KeyCode),
    LetGo(KeyCode),
    Tap(KeyCode),
    Click,
    /// Holds the left button down, or lets it up.
    Press(bool),
    /// The same with the right.
    PressRight(bool),
    /// Has something from the panel in hand.
    Have(&'static str),
    /// Keeps the view on the scene's mark of that number, or stops keeping it on anything.
    Watch(Option<usize>),
    /// Turns to face so many degrees round from north and that far down.
    Face(f32, f32),
    /// A picture from their eyes, and one from so far to their right, up and behind.
    Eyes(&'static str),
    Outside(&'static str, Vec3),
    /// Something the script does to the world and not by the controls.
    Happens(fn(&mut Context, Vec3)),
    /// Prints where the marks have got to.
    Say(&'static str),
    /// Prints what's been done to anybody, who knows, who's been put away and how much blood there is about.
    Known(&'static str),
}

use Do::*;

struct Scene {
    name: &'static str,
    at: Vec3,
    /// Degrees round from north, to the left.
    facing: f32,
    set: fn(&mut Context, Vec3) -> Vec<Mark>,
    script: &'static [(f32, Do)],
    lasts: f32,
}

/// Where the game starts, in the mall, and in an aisle of ordinary shelving.
const MALL: Vec3 = Vec3::new(crate::shop::START.0.x, 0.0, crate::shop::START.0.z);

fn aisle() -> Vec3 {
    Vec3::new(16.0, 0.0, long_run_z(8) + 0.55 + 0.75)
}

fn nothing(_: &mut Context, _: Vec3) -> Vec<Mark> {
    Vec::new()
}

/// Something heavy and quick in the middle of them, as from a car.
fn struck(ctx: &mut Context, at: Vec3) {
    let ball = Body::new_dynamic(Shape::sphere(0.3), 800.0).with_position(at + Vec3::new(0.3, 1.0, -2.2)).with_velocity(Vec3::new(-0.3, 0.5, 8.0));
    ctx.spawn(ball, Material::STEEL);
}

fn a_trolley(ctx: &mut Context, at: Vec3) -> Vec<Mark> {
    vec![Mark::Thing(Trolley::new(ctx, at + Vec3::new(-1.35, 0.0, 0.0), -1.57, 2).let_go(ctx))]
}

fn a_box(ctx: &mut Context, at: Vec3) -> Vec<Mark> {
    let small = Body::new_dynamic(Shape::cuboid(Vec3::new(0.2, 0.15, 0.15)), 220.0).with_position(at + Vec3::new(-1.0, 0.16, 0.0));
    let wall = Body::new_dynamic(Shape::cuboid(Vec3::new(0.35, 0.35, 0.35)), 260.0).with_position(at + Vec3::new(-1.5, 0.36, 1.6));
    vec![Mark::Thing(ctx.spawn(small, Material::WOOD)), Mark::Thing(ctx.spawn(wall, Material::WOOD))]
}

fn stands(ctx: &mut Context, at: Vec3) -> usize {
    let who = Person { clothes: crate::CLOTHES.to_vec(), ..Person::new(Build::FIT_MAN, 1.76, 21) };
    spawn_person(ctx, at + Vec3::new(-0.95, 0.0, 0.0), 1.57, &who)
}

fn somebody(ctx: &mut Context, at: Vec3) -> Vec<Mark> {
    let h = stands(ctx, at);
    vec![Mark::Limb(h, 8), Mark::Limb(h, 2)]
}

fn a_body(ctx: &mut Context, at: Vec3) -> Vec<Mark> {
    let h = stands(ctx, at + Vec3::new(-0.9, 0.0, 0.0));
    ctx.humans[h].vitals.alive = false;
    ctx.humans[h].vitals.conscious = false;
    ctx.knock_out(h);
    vec![Mark::Limb(h, 6), Mark::Limb(h, 9)]
}

/// Somebody lying a pace off, out cold.
fn somebody_down(ctx: &mut Context, at: Vec3) -> Vec<Mark> {
    let h = stands(ctx, at + Vec3::new(-0.5, 0.0, 0.0));
    ctx.knock_out(h);
    vec![Mark::Limb(h, 2), Mark::Limb(h, 4)]
}

/// Somebody dead behind them, and the place in front to put them.
fn a_body_by(ctx: &mut Context, at: Vec3, hide: usize) -> Vec<Mark> {
    let (stands, facing) = HIDES[hide];
    let who = Person { clothes: crate::CLOTHES.to_vec(), ..Person::new(Build::FIT_MAN, 1.76, 50 + hide as u64) };
    let h = spawn_person(ctx, at + facing * 0.95, 0.0, &who);
    ctx.humans[h].vitals.alive = false;
    ctx.humans[h].vitals.conscious = false;
    ctx.knock_out(h);
    vec![Mark::Limb(h, 9), Mark::Place(stands + Vec3::Y * if hide < 2 { 0.85 } else { 1.1 })]
}

/// Somebody with their back to them, in the store room by themselves.
fn alone(ctx: &mut Context, at: Vec3) -> Vec<Mark> {
    let who = Person { clothes: crate::CLOTHES.to_vec(), ..Person::new(Build::FIT_MAN, 1.74, 33) };
    let h = spawn_person(ctx, at + Vec3::new(-0.85, 0.0, 0.0), -1.57, &who);
    vec![Mark::Limb(h, 2), Mark::Limb(h, 6), Mark::Place(at + Vec3::new(-0.9, 0.0, 0.0))]
}

/// Somebody lying in an aisle with the shop going on round them.
fn left_lying(ctx: &mut Context, at: Vec3) -> Vec<Mark> {
    let lies = at + Vec3::new(-7.0, 0.0, 0.0);
    let who = Person { clothes: crate::CLOTHES.to_vec(), ..Person::new(Build::FIT_MAN, 1.76, 70) };
    let h = spawn_person(ctx, lies, 1.57, &who);
    ctx.humans[h].vitals.alive = false;
    ctx.humans[h].vitals.conscious = false;
    ctx.knock_out(h);
    vec![Mark::Limb(h, 2)]
}

const SIDE: Vec3 = Vec3::new(2.6, 0.4, 0.4);
/// Looking down over their shoulder, where there are walls about.
const OVER: Vec3 = Vec3::new(0.7, 1.3, 1.1);
/// What's done with a body at each of the places: opened, the body taken by the wrist and put in, and shut.
#[rustfmt::skip]
const PUT_AWAY: &[(f32, Do)] = &[
    (0.5, Watch(Some(1))), (1.0, Tap(KeyF)), (1.9, Eyes("a_open")), (2.0, Watch(Some(0))), (2.7, Tap(KeyG)), (3.6, Watch(Some(1))), (4.6, Eyes("b_brought")), (4.7, Outside("c_brought", OVER)), (4.8, Tap(KeyF)), (5.3, Outside("d_heaving", OVER)), (5.7, Outside("e_heaving", OVER)), (6.6, Eyes("f_in")), (6.7, Outside("g_in", OVER)), (6.9, Tap(KeyF)), (7.2, Eyes("h_shutting")), (8.0, Eyes("i_shut")), (8.1, Outside("j_shut", OVER)), (8.2, Known("shut in")),
];
const LEFT_SIDE: Vec3 = Vec3::new(-2.6, 0.4, 0.4);

#[rustfmt::skip]
fn scenes() -> Vec<Scene> {
    vec![
        Scene { name: "knocked down and up again", at: MALL, facing: 0.0, set: nothing, lasts: 5.0, script: &[
            (0.2, Happens(struck)), (0.8, Outside("a_down", LEFT_SIDE)), (1.2, Eyes("b_down")), (1.4, Tap(KeyV)), (1.5, Outside("c_rising", LEFT_SIDE)), (1.62, Outside("d_rising", LEFT_SIDE)), (1.75, Outside("e_rising", LEFT_SIDE)), (2.1, Outside("f_up", LEFT_SIDE)), (2.4, Eyes("g_up")), (3.0, Hold(KeyW)), (4.6, LetGo(KeyW)), (4.6, Outside("h_away", LEFT_SIDE)),
        ] },
        Scene { name: "a trolley", at: MALL, facing: 90.0, set: a_trolley, lasts: 7.0, script: &[
            (0.1, Watch(Some(0))), (0.6, Eyes("a_ready")), (0.7, Tap(KeyG)), (1.2, Watch(None)), (1.3, Face(90.0, 18.0)), (1.6, Eyes("b_held")), (1.7, Hold(KeyW)), (3.4, Say("pushed")), (3.4, Outside("c_pushing", SIDE)), (3.6, LetGo(KeyW)), (4.0, Hold(KeyS)), (5.6, Say("pulled")), (5.6, Outside("d_pulling", SIDE)), (5.8, LetGo(KeyS)), (6.2, Tap(KeyG)), (6.8, Say("let go")),
        ] },
        Scene { name: "a box", at: MALL, facing: 90.0, set: a_box, lasts: 7.5, script: &[
            (0.1, Watch(Some(0))), (0.7, Eyes("a_ready")), (0.8, Tap(KeyG)), (1.05, Outside("b_reaching", SIDE)), (1.8, Watch(None)), (1.8, Face(90.0, 10.0)), (2.4, Say("picked up")), (2.4, Eyes("c_carried")), (2.5, Outside("d_carried", SIDE)), (2.6, Hold(KeyW)), (4.0, Outside("e_walking", SIDE)), (4.2, LetGo(KeyW)), (4.6, Click), (4.75, Outside("f_thrown", SIDE)), (6.8, Say("thrown")),
        ] },
        Scene { name: "off a shelf", at: aisle(), facing: 0.0, set: nothing, lasts: 4.5, script: &[
            (0.2, Face(0.0, 6.0)), (0.7, Eyes("a_ready")), (0.8, Tap(KeyG)), (1.8, Eyes("b_taken")), (1.9, Outside("c_taken", SIDE)), (2.0, Hold(KeyS)), (2.6, LetGo(KeyS)), (3.0, Outside("c2_carried", SIDE)), (3.1, Eyes("c3_carried")), (3.2, Tap(KeyG)), (4.2, Eyes("d_put_down")),
        ] },
        Scene { name: "somebody by the wrist", at: MALL, facing: 90.0, set: somebody, lasts: 6.0, script: &[
            (0.1, Watch(Some(0))), (0.6, Eyes("a_ready")), (0.7, Tap(KeyG)), (1.3, Eyes("b_held")), (1.4, Outside("c_held", SIDE)), (1.5, Watch(Some(1))), (1.6, Hold(KeyS)), (3.2, Say("pulled")), (3.2, Outside("d_pulled", SIDE)), (3.4, LetGo(KeyS)), (4.4, Outside("e_still", SIDE)), (4.6, Tap(KeyG)), (5.6, Outside("f_let_go", SIDE)),
        ] },
        Scene { name: "a body by the ankle", at: MALL, facing: 90.0, set: a_body, lasts: 9.5, script: &[
            (2.0, Watch(Some(0))), (2.6, Eyes("a_ready")), (2.7, Tap(KeyG)), (3.1, Outside("b_stooping", SIDE)), (3.7, Say("taken")), (3.7, Watch(Some(1))), (3.8, Hold(KeyS)), (5.4, Eyes("c_dragging")), (5.5, Outside("d_dragging", SIDE)), (7.0, Say("dragged")), (7.0, LetGo(KeyS)), (7.6, Tap(KeyG)), (8.8, Say("put down")), (8.8, Outside("e_put_down", SIDE)),
        ] },
        Scene { name: "a killing nobody sees", at: Vec3::new(-6.0, 0.0, 24.0), facing: 90.0, set: alone, lasts: 17.0, script: &[
            (0.1, Have("machete")), (0.2, Watch(Some(0))), (0.9, Eyes("a_behind")), (1.0, Click), (1.9, Click), (2.8, Click), (3.0, Outside("b_done", SIDE)), (3.7, Click), (5.0, Known("killed")), (5.0, Eyes("c_down")), (5.2, Tap(KeyX)), (5.4, Watch(Some(1))), (6.0, Tap(KeyG)), (6.9, Hold(KeyS)), (8.6, LetGo(KeyS)), (8.7, Eyes("d_trail")), (8.8, Tap(KeyG)),
            (9.2, Have("mop")), (9.4, Watch(Some(2))), (10.0, Hold(KeyW)), (10.5, LetGo(KeyW)), (10.8, Eyes("e_before")), (11.0, Watch(None)), (11.0, Press(true)), (11.4, Face(112.0, 42.0)), (12.0, Face(90.0, 44.0)), (12.6, Face(68.0, 42.0)), (13.0, Eyes("f_mopping")), (13.1, Outside("g_mopping", SIDE)), (13.3, Face(80.0, 54.0)), (13.9, Face(104.0, 54.0)), (14.5, Face(100.0, 34.0)), (15.0, Face(78.0, 34.0)), (15.4, Press(false)), (15.6, Face(90.0, 43.0)), (16.2, Eyes("h_after")), (16.3, Known("mopped")),
        ] },
        Scene { name: "struck where they lie", at: MALL, facing: 90.0, set: somebody_down, lasts: 8.6, script: &[
            (0.1, Have("longsword")), (1.8, Watch(Some(0))), (2.5, Eyes("a_ready")), (2.6, Click), (2.75, Outside("b_raised", SIDE)), (2.85, Eyes("c_raised")), (2.95, Outside("d_down", SIDE)), (3.0, Eyes("e_down")), (3.05, Outside("f_down", SIDE)), (3.2, Outside("g_landed", SIDE)), (3.25, Eyes("h_landed")), (4.0, Known("cut")),
            (4.1, Have("kitchen knife")), (4.9, Watch(Some(1))), (5.4, PressRight(true)), (5.5, Click), (5.7, Outside("i_stooping", SIDE)), (5.8, Eyes("j_stabbing")), (5.9, Outside("k_stabbing", SIDE)), (6.05, Outside("l_in", SIDE)), (6.1, Eyes("m_in")), (6.2, PressRight(false)), (6.8, Outside("n_up_again", SIDE)), (6.9, Known("stabbed")),
            (7.0, Have("baseball bat")), (7.4, Watch(Some(0))), (7.6, Click), (7.9, Outside("o_bat", SIDE)), (8.0, Outside("p_bat", SIDE)), (8.1, Eyes("q_bat")),
        ] },
        Scene { name: "in the freezer", at: HIDES[0].0 + Vec3::X * 1.25, facing: 90.0, set: |ctx, at| a_body_by(ctx, at, 0), lasts: 8.6, script: PUT_AWAY },
        Scene { name: "in the bin", at: HIDES[1].0 - Vec3::Z * 1.35, facing: 180.0, set: |ctx, at| a_body_by(ctx, at, 1), lasts: 8.6, script: PUT_AWAY },
        Scene { name: "in the cupboard", at: HIDES[2].0 + Vec3::new(-1.75, 0.0, -0.35), facing: -90.0, set: |ctx, at| a_body_by(ctx, at, 2), lasts: 8.6, script: PUT_AWAY },
        Scene { name: "in the cage", at: HIDES[3].0 - Vec3::Z * 1.7, facing: 180.0, set: |ctx, at| a_body_by(ctx, at, 3), lasts: 8.6, script: PUT_AWAY },
        Scene { name: "left to be found", at: aisle(), facing: 90.0, set: left_lying, lasts: 40.0, script: &[
            (1.0, Watch(Some(0))), (2.0, Eyes("a_left")), (2.0, Known("left")), (10.0, Known("10 s on")), (10.0, Eyes("b_10_s")), (20.0, Known("20 s on")), (20.0, Eyes("c_20_s")), (39.0, Known("39 s on")), (39.0, Eyes("d_39_s")),
        ] },
    ]
}

pub struct Hands {
    dir: PathBuf,
    scenes: Vec<Scene>,
    which: usize,
    frame: usize,
    next: usize,
    marks: Vec<Mark>,
    watched: Option<usize>,
    /// Turning the view: degrees a frame, and frames left of it.
    turning: Option<(Vec2, usize)>,
    tapped: Vec<KeyCode>,
    clicked: bool,
    /// A picture wanted from outside once this frame's been played, and their own view, to go back to.
    outside: Option<(PathBuf, Vec3)>,
    own: Option<Camera>,
}

impl Hands {
    pub fn new(dir: PathBuf, only: Option<String>) -> Hands {
        std::fs::create_dir_all(&dir).expect("cannot make the folder for the pictures");
        let only = only.unwrap_or_default();
        let scenes = scenes().into_iter().filter(|s| s.name.contains(&only)).collect();
        Hands { dir, scenes, which: 0, frame: 0, next: 0, marks: Vec::new(), watched: None, turning: None, tapped: Vec::new(), clicked: false, outside: None, own: None }
    }

    fn place(ctx: &Context, mark: Mark) -> Option<Vec3> {
        let id = match mark {
            Mark::Thing(id) => id,
            Mark::Limb(h, segment) => *ctx.humans.get(h)?.parts.get(segment)?,
            Mark::Place(at) => return Some(at),
        };
        Some(ctx.world.body(ctx.objects.get(id)?.body?)?.position)
    }

    /// Works the controls for a frame, and says what's to be had from the panel; none once it's over.
    pub fn play(&mut self, ctx: &mut Context, player: Option<usize>) -> Option<Vec<Entry>> {
        // back behind their eyes before anything's done by where those are
        if let Some(own) = self.own.take() {
            ctx.camera = own;
        }
        self.tapped.drain(..).for_each(|key| ctx.input.set_key(key, false));
        if std::mem::take(&mut self.clicked) {
            ctx.input.set_button(MouseButton::Left, false);
        }
        let scene = self.scenes.get(self.which)?;
        let (at, frame) = (scene.at, self.frame);
        self.frame += 1;
        if frame == 0 {
            if let Some(human) = player {
                retire(ctx, human);
            }
            crate::feel::clear(ctx, at);
            // and nothing left of the scene before
            for mark in self.marks.drain(..) {
                match mark {
                    Mark::Thing(id) => ctx.despawn(id),
                    Mark::Limb(h, _) => retire(ctx, h),
                    Mark::Place(_) => {}
                }
            }
            println!("{}", scene.name);
            self.marks = (scene.set)(ctx, at);
            ctx.camera.yaw = scene.facing.to_radians();
            ctx.camera.pitch = 0.0;
            ctx.camera.position = at + Vec3::Y * 1.7 - ctx.camera.forward().with_y(0.0) * 0.5;
            return Some(vec![Entry::Body]);
        }
        let now = (frame as f32 - 30.0) / 60.0;
        let mut wanted = Vec::new();
        while let Some(&(_, step)) = scene.script.get(self.next).filter(|s| s.0 <= now) {
            self.next += 1;
            let file = |name: &str| self.dir.join(format!("{}_{name}.bmp", scene.name.replace(' ', "_")));
            match step {
                Hold(key) => ctx.input.set_key(key, true),
                LetGo(key) => ctx.input.set_key(key, false),
                Tap(key) => {
                    ctx.input.set_key(key, true);
                    self.tapped.push(key);
                }
                Click => {
                    ctx.input.set_button(MouseButton::Left, true);
                    self.clicked = true;
                }
                Press(down) => ctx.input.set_button(MouseButton::Left, down),
                PressRight(down) => ctx.input.set_button(MouseButton::Right, down),
                Have(name) => wanted.extend(HAND_TOOLS.iter().find(|t| t.name == name).map(|t| Entry::Item(ItemKind::Tool(t)))),
                Known(when) => {
                    println!("  {when}: {:.0} mL of blood about, {} pieces of news", ctx.gore.spilt() * 1e6, ctx.news(0).len());
                    for deed in ctx.deeds() {
                        println!("    {} hurt with {}, dead {}, seen by {} ({} saw who), found {}", deed.number, deed.with, deed.died.is_some(), deed.seen.len(), deed.seen.iter().filter(|s| s.1).count(), deed.found.is_some());
                    }
                    for (k, stash) in ctx.stashes().iter().enumerate().filter(|&(k, _)| !ctx.stashed(k).is_empty()) {
                        println!("    {} in the {}, which is {}", ctx.stashed(k).len(), stash.name, if stash.is_open() { "open" } else { "shut" });
                    }
                }
                Watch(mark) => self.watched = mark,
                Face(round, down) => {
                    let turn = (ctx.camera.yaw - round.to_radians() + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    self.turning = Some((Vec2::new(turn, ctx.camera.pitch + down.to_radians()) / 15.0, 15));
                }
                Eyes(name) => ctx.renderer.screenshot(file(name)),
                Outside(name, from) => self.outside = Some((file(name), from)),
                Happens(what) => what(ctx, at),
                Say(when) => {
                    let me = player.and_then(|h| Self::place(ctx, Mark::Limb(h, 0))).unwrap_or_default();
                    let marks: Vec<String> = self.marks.iter().filter_map(|&m| Self::place(ctx, m)).map(|p| format!("{:.2} m off at {:.2} high", (p - me).with_y(0.0).length(), p.y)).collect();
                    println!("  {when}: they've gone {:.2} m, it's {}", (me - at).with_y(0.0).length(), marks.join(", "));
                }
            }
        }
        if let Some((turn, left)) = &mut self.turning {
            ctx.input.mouse_delta += *turn / 0.0022;
            *left -= 1;
            if *left == 0 {
                self.turning = None;
            }
        }
        if let Some(to) = self.watched.and_then(|k| Self::place(ctx, *self.marks.get(k)?)).map(|p| (p - ctx.camera.position).normalize()) {
            let ahead = ctx.camera.forward();
            let right = (ahead.x * to.z - ahead.z * to.x).atan2(ahead.x * to.x + ahead.z * to.z);
            ctx.input.mouse_delta += Vec2::new(right, ahead.y.asin() - to.y.asin()).clamp_length_max(0.09) / 0.0022;
        }
        if now >= scene.lasts {
            ctx.input.set_button(MouseButton::Left, false);
            ctx.input.set_button(MouseButton::Right, false);
            for key in [KeyW, KeyS, KeyG, KeyV, KeyF, KeyX] {
                ctx.input.set_key(key, false);
            }
            (self.which, self.frame, self.next, self.watched, self.turning) = (self.which + 1, 0, 0, None, None);
        }
        Some(wanted)
    }

    /// Once the frame's been played: steps outside them for the picture, if one's wanted.
    pub fn look(&mut self, ctx: &mut Context, player: Option<usize>) {
        let Some((file, from)) = self.outside.take() else { return };
        let Some(me) = player.and_then(|h| Self::place(ctx, Mark::Limb(h, 0))) else { return };
        self.own = Some(ctx.camera);
        let ahead = ctx.camera.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
        let eye = me + ahead.cross(Vec3::Y) * from.x + Vec3::Y * from.y - ahead * from.z;
        crate::look_at(ctx, eye, me.with_y(me.y - 0.1) + ahead * 0.6);
        ctx.renderer.set_hidden_head_meshes(None, None);
        ctx.renderer.screenshot(file);
    }
}
