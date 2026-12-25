//! `--visit <dir>`: the game itself, from its own start, played through its own controls by a script nobody sees, one step a frame,
//! with pictures, so what's looked at is what's played. `--stroll <dir>` goes down the High Street the same way.

use crate::panel::Entry;
use glengine::glam::{Vec2, Vec3};
use glengine::physics::BodyKind;
use glengine::{Context, ItemKind, KeyCode, MouseButton, PowerMove, Stance, GUNS, HAND_TOOLS};
use std::path::PathBuf;
use KeyCode::*;

enum Step {
    Hold(KeyCode),
    LetGo(KeyCode),
    Tap(KeyCode),
    Click(MouseButton),
    Press(MouseButton),
    Release(MouseButton),
    /// Turns the view, degrees right and down, over so many seconds.
    Look(f32, f32, f32),
    /// Turns to face that way, along x and z.
    Face(f32, f32),
    /// Keeps the view down the middle of the High Street from wherever they've got to.
    Follow,
    /// Keeps the view on whoever's nearest and still up, or stops.
    Seek(bool),
    /// The same, and walks up to them till they're in arm's reach.
    Close(bool),
    /// Keeps the view on whoever was hurt last, wherever they've got to, or stops.
    Watch(bool),
    Pick(Entry),
    Gun(&'static str),
    Tool(&'static str),
    Picture(&'static str),
}

use Step::*;

/// What's done and when, seconds in.
#[rustfmt::skip]
const SCRIPT: &[(f32, Step)] = &[
    (0.6, Picture("01_start")),
    (0.7, Hold(KeyW)), (2.6, Picture("02_way_in")), (4.4, Picture("03_in")),
    (4.5, Hold(ShiftLeft)), (4.5, Look(-6.0, 0.0, 0.5)), (6.2, Picture("04_running")), (7.4, LetGo(ShiftLeft)), (7.9, LetGo(KeyW)),
    (8.2, Look(42.0, 6.0, 0.5)), (8.9, Picture("05_shelf")),
    (9.0, Tool("longsword")), (9.8, Picture("06_sword")), (10.0, Close(true)), (16.0, Click(MouseButton::Left)), (16.3, Close(false)), (16.3, Watch(true)), (16.4, Picture("07_cut")), (17.3, Picture("08_cut")), (17.5, Watch(false)),
    (17.6, Tap(KeyX)), (17.8, Gun("5.56 rifle")), (18.6, Picture("09_rifle")), (18.8, Press(MouseButton::Right)), (19.4, Picture("10_aiming")),
    (19.5, Press(MouseButton::Left)), (19.6, Look(20., 0.0, 1.2)), (19.9, Picture("11_firing")), (20.9, Release(MouseButton::Left)), (21., Release(MouseButton::Right)), (21.3, Picture("12_after")),
    (21.6, Tap(Tab)), (21.8, Picture("13_panel")), (22., Tap(Tab)), (22.2, Picture("14_shut")),
    (22.3, Seek(true)), (22.5, Hold(ShiftLeft)), (22.5, Hold(KeyW)), (25.5, LetGo(KeyW)), (25.5, LetGo(ShiftLeft)), (25.7, Picture("15_someone")),
    (25.8, Press(MouseButton::Right)), (26.3, Press(MouseButton::Left)), (26.42, Picture("16_shot")), (26.6, Release(MouseButton::Left)), (26.8, Picture("17_down")), (27., Release(MouseButton::Right)), (27.6, Picture("18_panic")),
    (28., Tap(KeyX)), (28.2, Tool("machete")), (28.4, Hold(ShiftLeft)), (28.4, Hold(KeyW)), (30., Click(MouseButton::Left)), (30.6, Click(MouseButton::Left)), (30.75, Picture("19_cut")), (31.2, Click(MouseButton::Left)), (31.8, Click(MouseButton::Left)), (32., Picture("20_cut")),
    (32.4, Click(MouseButton::Left)), (33., Click(MouseButton::Left)), (33.2, Picture("21_cut")), (33.4, LetGo(KeyW)), (33.4, LetGo(ShiftLeft)),
    (33.6, Tap(KeyX)), (33.8, Pick(Entry::Power(PowerMove::ShrineDismantle))), (34.2, Press(MouseButton::Left)), (34.9, Release(MouseButton::Left)), (35.1, Picture("22_power")), (35.8, Picture("23_after")),
    (36., Seek(false)), (36., Look(156., 12.0, 0.8)), (37.2, Picture("24_behind")),
    (37.3, Face(-1.0, 0.0)), (37.6, Hold(ShiftLeft)), (37.6, Hold(KeyW)), (41.4, LetGo(KeyW)), (41.4, LetGo(ShiftLeft)),
    (41.6, Pick(Entry::Power(PowerMove::TkRise))), (41.8, Press(MouseButton::Left)), (44.2, Picture("25_rise")), (44.6, Click(MouseButton::Right)), (45., Release(MouseButton::Left)), (45.3, Picture("26_slam")),
    (45.8, Pick(Entry::Power(PowerMove::TkOrbit))), (49., Picture("27_orbit")), (49.2, Click(MouseButton::Left)), (49.4, Picture("28_flung")),
    (50., Pick(Entry::Power(PowerMove::TkPush))), (50.2, Press(MouseButton::Left)), (51.6, Release(MouseButton::Left)), (51.8, Picture("29_push")), (52.6, Picture("30_pushed")),
    (53., Pick(Entry::Power(PowerMove::TkFlight))), (53.2, Hold(KeyW)), (53.2, Press(MouseButton::Left)), (55., Picture("31_flight")), (55.4, Release(MouseButton::Left)), (55.4, LetGo(KeyW)), (55.6, Click(MouseButton::Left)), (59.6, Picture("32_landed")),
];
const END: f32 = 60.4;

/// From the square to the far end of the High Street down the middle of the road, at a run and then at a walk.
const STROLL_FROM: (Vec3, Vec3) = (Vec3::new(104.0, 0.0, -27.5), Vec3::new(118.0, 0.0, -14.5));
/// The middle of the road, x and z.
const DOWN: [Vec2; 11] = [
    Vec2::new(119.0, -13.4),
    Vec2::new(140.0, 4.5),
    Vec2::new(160.0, 22.0),
    Vec2::new(180.0, 41.0),
    Vec2::new(200.0, 60.0),
    Vec2::new(212.0, 73.5),
    Vec2::new(225.0, 88.0),
    Vec2::new(242.0, 106.5),
    Vec2::new(260.0, 126.0),
    Vec2::new(280.0, 146.0),
    Vec2::new(300.0, 166.0),
];
#[rustfmt::skip]
const STROLL: &[(f32, Step)] = &[
    (0.6, Picture("s01_square")), (0.7, Follow), (0.7, Hold(KeyW)), (6.0, Picture("s02_top")),
    (9.0, Hold(ShiftLeft)), (13.0, Picture("s03_run")), (18.0, Picture("s04_run")),
    (24.0, LetGo(ShiftLeft)), (24.5, Look(35.0, 0.0, 0.5)), (25.2, Picture("s05_south_side")), (26.0, Look(-80.0, 0.0, 0.6)), (27.2, Picture("s06_north_side")), (27.5, Follow),
    (30.0, Hold(ShiftLeft)), (35.0, Picture("s07_ryemarket")), (41.0, Picture("s08_run")),
    (47.0, Picture("s09_end")), (47.2, LetGo(ShiftLeft)), (47.2, LetGo(KeyW)), (47.4, Look(180.0, 0.0, 1.2)), (49.4, Picture("s10_back")),
];
const STROLL_END: f32 = 50.0;

pub struct Visit {
    dir: PathBuf,
    script: &'static [(f32, Step)],
    end: f32,
    /// Where they start and what they're looking at, if it isn't where the game does.
    pub from: Option<(Vec3, Vec3)>,
    following: bool,
    /// Which of `DOWN` they're going to next.
    down: usize,
    frame: usize,
    next: usize,
    /// Turning the view: degrees a frame, and frames left of it.
    turning: Option<(Vec2, usize)>,
    /// Let go on the next frame.
    tapped: Vec<KeyCode>,
    clicked: Vec<MouseButton>,
    seeking: bool,
    closing: bool,
    watching: bool,
}

impl Visit {
    pub fn stroll(dir: PathBuf) -> Self {
        Self { script: STROLL, end: STROLL_END, from: Some(STROLL_FROM), ..Self::new(dir) }
    }

    pub fn new(dir: PathBuf) -> Self {
        Self { dir, script: SCRIPT, end: END, from: None, following: false, down: 0, frame: 0, next: 0, turning: None, tapped: Vec::new(), clicked: Vec::new(), seeking: false, closing: false, watching: false }
    }

    /// Works the controls for a frame, and says what's to be had from the panel, if anything; none once it's over.
    pub fn play(&mut self, ctx: &mut Context, player: Option<usize>) -> Option<Vec<Entry>> {
        let now = self.frame as f32 / 60.0;
        self.frame += 1;
        self.tapped.drain(..).for_each(|key| ctx.input.set_key(key, false));
        self.clicked.drain(..).for_each(|button| ctx.input.set_button(button, false));
        let mut wanted = Vec::new();
        while let Some((_, step)) = self.script.get(self.next).filter(|s| s.0 <= now) {
            self.next += 1;
            match *step {
                Hold(key) => ctx.input.set_key(key, true),
                LetGo(key) => ctx.input.set_key(key, false),
                Tap(key) => {
                    ctx.input.set_key(key, true);
                    self.tapped.push(key);
                }
                Click(button) => {
                    ctx.input.set_button(button, true);
                    self.clicked.push(button);
                }
                Press(button) => ctx.input.set_button(button, true),
                Release(button) => ctx.input.set_button(button, false),
                Follow => self.following = true,
                Look(right, down, seconds) => {
                    self.following = false;
                    let frames = (seconds * 60.0).max(1.0);
                    self.turning = Some((Vec2::new(right, down) / frames, frames as usize));
                }
                Face(x, z) => {
                    let ahead = ctx.camera.forward();
                    let right = (ahead.x * z - ahead.z * x).atan2(ahead.x * x + ahead.z * z);
                    self.turning = Some((Vec2::new(right.to_degrees(), ahead.y.asin().to_degrees()) / 15.0, 15));
                }
                Seek(on) => self.seeking = on,
                Close(on) => {
                    (self.seeking, self.closing) = (on, on);
                    ctx.input.set_key(KeyW, false);
                    ctx.input.set_key(ShiftLeft, false);
                }
                Watch(on) => self.watching = on,
                Pick(entry) => wanted.push(entry),
                Gun(name) => wanted.extend(GUNS.iter().find(|g| g.name == name).map(|g| Entry::Item(ItemKind::Gun(g)))),
                Tool(name) => wanted.extend(HAND_TOOLS.iter().find(|t| t.name == name).map(|t| Entry::Item(ItemKind::Tool(t)))),
                Picture(name) => {
                    ctx.renderer.screenshot(self.dir.join(format!("{name}.bmp")));
                    // from their own eyes it's easy to miss that they're lying down
                    if let Some(who) = player.and_then(|h| ctx.humans.get(h)) {
                        let up = if who.limp || who.mind.stance != Stance::Up { "on the floor" } else { "up" };
                        let hurts: Vec<String> = who.injury_report().into_iter().filter(|i| !i.contains("bruised")).collect();
                        println!("{name}: {up}, pain {:.2}, {} bruises, {hurts:?}", who.mind.pain, who.injuries.len() - hurts.len());
                    }
                }
            }
        }
        if let Some((turn, left)) = &mut self.turning {
            // as many counts of the mouse as turn that far in the game
            ctx.input.mouse_delta += Vec2::new(turn.x.to_radians(), turn.y.to_radians()) / 0.0022;
            *left -= 1;
            if *left == 0 {
                self.turning = None;
            }
        }
        if self.following {
            let (at, ahead) = (Vec2::new(ctx.camera.position.x, ctx.camera.position.z), ctx.camera.forward());
            while self.down + 1 < DOWN.len() && DOWN[self.down].distance(at) < 7.0 {
                self.down += 1;
            }
            let off = DOWN[self.down] - at;
            let right = (ahead.x * off.y - ahead.z * off.x).atan2(ahead.x * off.x + ahead.z * off.y);
            ctx.input.mouse_delta += Vec2::new(right, ahead.y.asin()).clamp_length_max(0.06) / 0.0022;
        }
        if self.seeking || self.watching {
            let (eye, ahead) = (ctx.camera.position, ctx.camera.forward());
            let up = |h: &usize| ctx.humans[*h].vitals.alive && ctx.humans[*h].vitals.conscious && ctx.humans[*h].mind.stance == Stance::Up;
            let hurt = |h: &usize| ctx.humans[*h].injuries.iter().map(|i| i.time).max_by(f32::total_cmp);
            let chest = |h: usize| ctx.world.body(ctx.objects.get(*ctx.humans[h].parts.get(2)?)?.body?).map(|b| b.position);
            let woken = (0..ctx.humans.len()).filter(|h| Some(*h) != player).filter(up).filter_map(chest);
            // whoever's in plain sight, before anybody on the far side of a shelf, or of a counter if they're to be walked up to
            let shut = |from: Vec3, to: Vec3| ctx.world.raycast_filtered(from, (to - from).normalize(), to.distance(from) - 0.5, |_, b| b.kind == BodyKind::Static).is_some();
            let low = |at: Vec3| at.with_y(eye.y - 1.0);
            let hid = |at: &Vec3| shut(eye, *at) || (self.closing && shut(low(eye), low(*at)));
            let near = |a: &Vec3, b: &Vec3| (hid(a), a.distance(eye)).partial_cmp(&(hid(b), b.distance(eye))).unwrap();
            let nearest = if self.watching {
                let last = (0..ctx.humans.len()).filter(|h| Some(*h) != player && hurt(h).is_some()).max_by(|a, b| hurt(a).partial_cmp(&hurt(b)).unwrap());
                last.and_then(chest)
            } else {
                ctx.puppets().map(|(_, p)| p.at() + Vec3::Y * 1.25).chain(woken).min_by(near)
            };
            if self.closing {
                // at a run till they're nearly there, or somebody walking on is never caught up with
                let off = nearest.map_or(0.0, |at| (at - eye).with_y(0.0).length());
                ctx.input.set_key(KeyW, off > 1.15);
                ctx.input.set_key(ShiftLeft, off > 2.5);
            }
            if let Some(to) = nearest.map(|at| (at - eye).normalize()) {
                let right = (ahead.x * to.z - ahead.z * to.x).atan2(ahead.x * to.x + ahead.z * to.z);
                let turn = Vec2::new(right, ahead.y.asin() - to.y.asin());
                ctx.input.mouse_delta += turn.clamp_length_max(0.09) / 0.0022;
            }
        }
        (now < self.end).then_some(wanted)
    }
}
