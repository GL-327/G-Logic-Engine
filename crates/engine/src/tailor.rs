//! How clothes are shaped. Each build is measured once, all the way round at every centimeter of its height, as a tailor
//! does with a tape: pulled taut from one thing that stands out to the next, so it runs straight across between the shoulder
//! blades and doesn't go into the small of the back. A garment is that with room in it, hanging straight down from whatever
//! last held it out, drawn in again where it's ribbed, and folded where cloth folds. The shader lights the same folds
//! (`trunk_folds` and the rest in clothes.wgsl), which is how they're still there on someone too far off to be given the triangles.

use crate::build::{Build, Sex};
use crate::cloth::{Cut, Fit, Garment};
use crate::flesh::{self, spread, Blend, Template, Vertex};
use crate::landmarks::Landmarks;
use glam::{Mat4, Vec2, Vec3};
use glengine_physics::HashMap;
use glengine_render::{Anatomy, Bounded, Form};
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};
use std::sync::{LazyLock, Mutex, OnceLock};

/// How many ways round, and how far apart up and down, a body's measured, m.
const ROUND: usize = 72;
const STEP: f32 = 0.01;
/// Up to this far above and below it a height is asked how far out it might be, m, which is further than a few cells of the
/// grid a garment's cut from.
const ABOUT: f32 = 0.06;

/// What goes round a trunk, an arm or a leg: how far out it is from the line up its middle, every way round at every height.
#[derive(Clone)]
pub(crate) struct Tube {
    middle: Vec2,
    low: f32,
    out: Vec<[f32; ROUND]>,
    /// The least and the most it's out within `ABOUT` of each height.
    about: Vec<[f32; 2]>,
}

fn way(k: usize) -> Vec2 {
    let (across, forward) = (k as f32 / ROUND as f32 * TAU).sin_cos();
    Vec2::new(across, forward)
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The further out of two surfaces, run into each other over `soft` where they meet.
fn joined(a: f32, b: f32, soft: f32) -> f32 {
    let h = (soft - (a - b).abs()).max(0.0) / soft;
    a.max(b) + h * h * soft * 0.25
}

impl Tube {
    fn measured(body: &Bounded, middle: Vec2, low: f32, high: f32, reach: f32) -> Tube {
        let rows = ((high - low) / STEP).round() as usize + 1;
        let out = (0..rows)
            .into_par_iter()
            .map(|row| {
                let y = low + row as f32 * STEP;
                std::array::from_fn(|k| {
                    let mut far = reach;
                    for _ in 0..60 {
                        let at = middle + way(k) * far;
                        let depth = body.depth(Vec3::new(at.x, y, at.y));
                        if depth > -0.0005 {
                            return far;
                        }
                        far += depth.max(-0.05) * 0.8;
                        if far <= 0.0 {
                            break;
                        }
                    }
                    0.0
                })
            })
            .collect();
        Tube { middle, low, out, about: Vec::new() }
    }

    fn height(&self, row: usize) -> f32 {
        self.low + row as f32 * STEP
    }

    /// Pulled straight between whatever stands out furthest at each height, as a tape is.
    fn taut(mut self) -> Tube {
        let sines: [f32; ROUND] = std::array::from_fn(|n| (n as f32 / ROUND as f32 * TAU).sin());
        self.out.par_iter_mut().for_each(|row| {
            let own = *row;
            for k in 0..ROUND {
                // straight across from one way round to another crosses the way between them here
                for back in 1..ROUND / 2 {
                    let a = own[(k + ROUND - back) % ROUND];
                    for on in 1..ROUND / 2 - back {
                        let b = own[(k + on) % ROUND];
                        row[k] = row[k].max(a * b * sines[back + on] / (a * sines[back] + b * sines[on]).max(1e-6));
                    }
                }
            }
        });
        self
    }

    /// Hanging from whatever it lies over, coming in by `taper` for every meter down.
    fn hung(mut self, taper: f32) -> Tube {
        for row in (0..self.out.len() - 1).rev() {
            for k in 0..ROUND {
                self.out[row][k] = self.out[row][k].max(self.out[row + 1][k] - taper * STEP);
            }
        }
        self
    }

    /// Each height and way round of it put where `to` says, given the height, the way and how far out it is.
    fn changed(mut self, to: impl Fn(f32, Vec2, f32) -> f32) -> Tube {
        let low = self.low;
        for (row, all) in self.out.iter_mut().enumerate() {
            for (k, out) in all.iter_mut().enumerate() {
                *out = to(low + row as f32 * STEP, way(k), *out).max(0.0);
            }
        }
        self
    }

    /// Whichever's further out of this and `other`, which was measured at the same heights.
    fn with(mut self, other: &Tube) -> Tube {
        for (row, over) in self.out.iter_mut().zip(&other.out) {
            for (a, b) in row.iter_mut().zip(over) {
                *a = a.max(*b);
            }
        }
        self
    }

    /// `share` of the way from this to `other` at each height.
    fn towards(mut self, other: &Tube, share: impl Fn(f32) -> f32) -> Tube {
        for row in 0..self.out.len() {
            let t = share(self.height(row));
            for k in 0..ROUND {
                self.out[row][k] += (other.out[row][k] - self.out[row][k]) * t;
            }
        }
        self
    }

    /// Only what there is of it from `y` up.
    fn above(mut self, y: f32) -> Tube {
        let gone = (((y - self.low) / STEP).max(0.0) as usize).min(self.out.len() - 2);
        self.out.drain(..gone);
        self.low += gone as f32 * STEP;
        self
    }

    /// Cloth doesn't turn a corner in a centimeter.
    fn evened(mut self, times: usize) -> Tube {
        for _ in 0..times {
            let own = self.out.clone();
            for row in 1..own.len() - 1 {
                for k in 0..ROUND {
                    let beside = own[row][(k + 1) % ROUND] + own[row][(k + ROUND - 1) % ROUND];
                    self.out[row][k] = own[row][k] * 0.4 + (own[row - 1][k] + own[row + 1][k] + beside) * 0.15;
                }
            }
        }
        self
    }

    fn done(mut self) -> Tube {
        let reach = (ABOUT / STEP) as usize;
        let ends: Vec<[f32; 2]> = self.out.iter().map(|row| [row.iter().copied().fold(f32::MAX, f32::min), row.iter().copied().fold(0.0, f32::max)]).collect();
        self.about = (0..ends.len())
            .map(|row| {
                let near = &ends[row.saturating_sub(reach)..(row + reach + 1).min(ends.len())];
                [near.iter().map(|e| e[0]).fold(f32::MAX, f32::min), near.iter().map(|e| e[1]).fold(0.0, f32::max)]
            })
            .collect();
        self
    }

    /// How far inside it `p` is, m. That's straight out from the middle, so where it slopes the truth's less: past a few
    /// centimeters it's only said to be as far as it can't be nearer than.
    fn depth(&self, p: Vec3) -> f32 {
        let off = Vec2::new(p.x, p.z) - self.middle;
        let far = off.length();
        let round = (off.x.atan2(off.y) / TAU * ROUND as f32).rem_euclid(ROUND as f32);
        let (k, across) = (round as usize % ROUND, round.fract());
        let up = (p.y - self.low) / STEP;
        // past its ends it closes in at 45 degrees and more
        let past = (-up).max(up - (self.out.len() - 1) as f32).max(0.0) * STEP;
        let up = up.clamp(0.0, (self.out.len() - 1) as f32 - 1e-3);
        let (row, rise) = (up as usize, up.fract());
        let at = |row: usize| self.out[row][k] + (self.out[row][(k + 1) % ROUND] - self.out[row][k]) * across;
        let depth = at(row) + (at(row + 1) - at(row)) * rise - 1.5 * past - far;
        let [least, most] = self.about[row];
        if depth < 0.0 {
            depth.max(-(far - most).max(0.055))
        } else {
            depth.min((least - far).max(0.055))
        }
    }
}

/// Which way somebody's stood for what's cut round them: with their arms held out or hanging, and their feet apart or
/// together (see `flesh::spread`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stood {
    pub arms_out: bool,
    pub legs_out: bool,
}

impl Stood {
    pub(crate) const STANDING: Stood = Stood { arms_out: false, legs_out: false };
}

/// What of the body a piece of a garment goes round.
#[derive(Clone, Copy, PartialEq)]
enum Round {
    Trunk,
    Arm,
    Leg,
}

/// Part of somebody as it is, and with a tape pulled taut round it at every height.
struct Measure {
    own: Tube,
    taut: Tube,
}

impl Measure {
    fn of(own: Tube) -> Measure {
        Measure { taut: own.clone().taut(), own }
    }

    /// `how` much of the way from following the body to pulled taut round it.
    fn pulled(&self, how: f32) -> Tube {
        self.own.clone().towards(&self.taut, |_| how)
    }
}

/// A build measured for clothes.
struct Dummy {
    marks: Landmarks,
    /// The trunk to the crotch; the trunk and both legs as one, without and with the shoulders; the left arm and left leg.
    hips: Measure,
    body: Measure,
    shoulders: Measure,
    arm: Measure,
    leg: Measure,
    /// The body with its arms out and its feet apart, and with them together, for the skin nearest a point of cloth.
    apart: Bounded,
    arms_out: Bounded,
}

/// Whatever's out at the side is arm, as `Template` has it; from the armpit up what's there is the shoulder it hangs from.
fn is_arm(at: Vec3) -> bool {
    at.x.abs() > 0.18 && at.y < 1.38
}

fn is_shoulder(at: Vec3) -> bool {
    at.x.abs() > 0.14 && at.y >= 1.36
}

impl Dummy {
    fn of(t: &Template) -> &'static Dummy {
        static MADE: LazyLock<Mutex<HashMap<Build, &'static OnceLock<Dummy>>>> = LazyLock::new(Default::default);
        let slot = *MADE.lock().unwrap().entry(t.build).or_insert_with(|| Box::leak(Box::default()));
        slot.get_or_init(|| crate::workshop::apart(|| Dummy::new(t)))
    }

    fn new(t: &Template) -> Dummy {
        let marks = Landmarks::of(t.build);
        let outline = &t.insides.anatomy.outline;
        let some = |wanted: &dyn Fn(Vec3) -> bool| {
            let outline = outline.iter().filter(|(form, _)| wanted(flesh::center_of(form))).copied().collect();
            Bounded::new(&Anatomy { outline, fat: Vec::new(), parts: Vec::new() })
        };
        // trousers aren't cut round what a man's got in them, but hold it to him
        let genitals = |at: Vec3| t.build.genitals && at.cmpge(flesh::GENITALS.0).all() && at.cmple(flesh::GENITALS.1).all() && at.z > 0.05;
        let trunk = some(&|at| !is_arm(at) && !is_shoulder(at) && !genitals(at) && at.y > 0.74 && at.y < 1.56);
        let body = some(&|at| !is_arm(at) && !is_shoulder(at) && at.y < 1.56);
        let shoulders = some(&|at| !is_arm(at) && at.y > 1.0 && at.y < 1.56);
        let arm = some(&|at| at.x > 0.0 && (is_arm(at) || is_shoulder(at)));
        let leg = some(&|at| at.x > 0.02 && !is_arm(at) && at.y < 0.93);
        let (middle, wide) = (Vec2::new(0.0, -0.005), 0.45);
        // no more of either than cloth's ever near, since a pattern asks them for the skin under every point of it
        let near = |form: &Form| !small(form) && flesh::center_of(form).y < 1.56;
        let skin = |stood: &dyn Fn(usize) -> (Form, f32)| {
            let outline = (0..outline.len()).filter(|&k| near(&outline[k].0)).map(stood).collect();
            Bounded::new(&Anatomy { outline, fat: Vec::new(), parts: Vec::new() })
        };
        Dummy {
            hips: Measure::of(Tube::measured(&trunk, middle, 0.72, 1.1, wide)),
            body: Measure::of(Tube::measured(&body, middle, 0.42, 1.5, wide)),
            shoulders: Measure::of(Tube::measured(&shoulders, middle, 0.42, 1.5, wide)),
            arm: Measure::of(Tube::measured(&arm, Vec2::new(marks.arm_axis, 0.0), 0.8, 1.48, 0.2)),
            leg: Measure::of(Tube::measured(&leg, Vec2::new(0.09, 0.0), 0.0, 0.89, 0.25)),
            apart: skin(&|k| t.apart.outline[k]),
            arms_out: skin(&|k| if flesh::center_of(&outline[k].0).y < 0.72 { outline[k] } else { t.apart.outline[k] }),
            marks,
        }
    }
}

/// How high the folds in a cut stand, m, down the sleeves, the legs and the trunk. The shader's told the same by the surface
/// it's drawn with (`high` in clothes.wgsl).
#[derive(Clone, Copy, Default)]
struct Folds {
    arm: f32,
    leg: f32,
    trunk: f32,
}

/// The shape of a garment on a build, before what's worn under it pushes it out.
pub(crate) struct Shell {
    cut: Cut,
    trunk: Option<Tube>,
    arm: Option<Tube>,
    leg: Option<Tube>,
    /// What's close to the body and small goes round its own forms instead, stood with the arms and legs out.
    forms: Option<Bounded>,
    fit: Fit,
    folds: Folds,
}

/// From where a limb is held out back to hanging, on the left.
static ARM_DOWN: LazyLock<Mat4> = LazyLock::new(|| spread(7).inverse());
static LEG_IN: LazyLock<Mat4> = LazyLock::new(|| spread(4).inverse());

impl Shell {
    pub(crate) fn of(t: &Template, cut: Cut, fit: Fit) -> &'static Shell {
        type Slots = Mutex<HashMap<(Build, Cut, Fit), &'static OnceLock<Shell>>>;
        static MADE: LazyLock<Slots> = LazyLock::new(Default::default);
        let slot = *MADE.lock().unwrap().entry((t.build, cut, fit)).or_insert_with(|| Box::leak(Box::default()));
        slot.get_or_init(|| Shell::new(t, cut, fit))
    }

    fn new(t: &Template, cut: Cut, fit: Fit) -> Shell {
        let dummy = Dummy::of(t);
        let m = &dummy.marks;
        let mut shell = Shell { cut, trunk: None, arm: None, leg: None, forms: None, fit, folds: Folds::default() };
        // how much the cloth itself stands off, more than the room in it: what it's made of and what it's lined with
        let body = match cut {
            Cut::Coat => 0.016,
            Cut::Jack => 0.013,
            Cut::Hoodie | Cut::Fleece | Cut::Overcoat => 0.009,
            Cut::Jumper | Cut::Vest => 0.006,
            Cut::Jeans => 0.005,
            _ => 0.0035,
        };
        // a jack's laced to whoever's in it, however much there is of it
        let taper = if cut == Cut::Jack { 0.18 } else { [0.45, 0.16, 0.05][fit as usize] };
        let taut = [0.7, 1.0, 1.0][fit as usize];
        // it's held up by the shoulders and lies close on them and round the neck, whatever room there is below
        let held = |y: f32| 1.0 - 0.85 * smooth(m.armpit + 0.02, m.neck_front - 0.01, y);
        // a sleeve has less in it than a body does, and quilting stands off by itself
        let share = |sleeve: bool| if cut == Cut::Jack { 0.45 } else if sleeve { 0.6 } else { 1.0 };
        let room = |y: f32, sleeve: bool| fit.standoff(m, y, sleeve) * held(y) * share(sleeve);
        // pulled in to `snug` off the body over the last of it above an edge, as ribbing is, the cloth above bagging over it
        let ribbed = |tube: Tube, close: &Tube, edge: f32, rib: f32, bag: f32| {
            let snug = close.clone().changed(|_, _, out| out + 0.0045 + body * 0.5);
            tube.changed(|y, _, out| out + bag * (1.0 - ((y - edge - rib - 0.03) / 0.045).powi(2)).max(0.0)).towards(&snug, |y| 1.0 - smooth(edge + rib - 0.004, edge + rib + 0.02, y))
        };
        let ribs = match cut {
            Cut::Jumper => Some((0.055, 0.004)),
            Cut::Hoodie => Some((0.065, 0.007)),
            _ => None,
        };
        match cut {
            Cut::Shirt | Cut::Jack | Cut::TShirt | Cut::Blouse | Cut::Jumper | Cut::Hoodie | Cut::Fleece | Cut::Coat | Cut::Overcoat | Cut::Polo | Cut::Uniform | Cut::Vest => {
                let over = dummy.shoulders.taut.clone();
                // no further out to the side than the arm that hangs there leaves it, unless the body's as wide
                let beside = m.arm_axis - 0.02 + body;
                let mut trunk = dummy.body.pulled(taut).hung(taper).with(&over).changed(|y, way, out| {
                    let room = room(y, false);
                    let squeezed = if y < m.armpit { room.min((beside / way.x.abs().max(0.1) - out).max(0.002)) } else { room };
                    out + body * (0.6 + 0.4 * held(y)) + squeezed
                });
                if let Some((rib, bag)) = ribs {
                    trunk = ribbed(trunk, &dummy.body.taut, cut.hem(m), rib, bag);
                }
                if cut == Cut::Vest {
                    trunk = trunk.changed(|y, way, out| out + Cut::kit(y, way, out));
                }
                shell.trunk = Some(trunk.evened(2).done());
                if let Some(cuff) = cut.cuff(m) {
                    // it closes in the top of the shoulder, which the trunk goes over: any higher and that stood up in a point once
                    // the arm was let down
                    let close = dummy.arm.taut.clone().changed(|y, _, out| out * (1.0 - ((y - m.neck_front + 0.07) / 0.065).clamp(0.0, 1.0).powi(2)).sqrt());
                    let mut arm = close.clone().hung([0.3, 0.14, 0.06][fit as usize]).changed(|y, _, out| out + body * (0.6 + 0.4 * held(y)) + room(y, true));
                    if let Some((rib, bag)) = ribs {
                        arm = ribbed(arm, &close, cuff, rib, bag);
                    } else if matches!(cut, Cut::Coat | Cut::Fleece | Cut::Shirt) {
                        // done up at the wrist
                        arm = ribbed(arm, &close.changed(|_, _, out| out + 0.004), cuff, 0.03, 0.004);
                    }
                    shell.arm = Some(arm.evened(2).above(cuff - 0.05).done());
                }
            }
            Cut::Trousers | Cut::Jeans | Cut::Leggings | Cut::Hose => {
                let tight = matches!(cut, Cut::Leggings | Cut::Hose);
                let (room, taut) = if tight { (0.001, 0.55) } else { ([0.003, 0.006, 0.013][fit as usize], 0.9) };
                // the seat's cut to go round rather than up between the buttocks, and closes under the crotch, with some room in
                // front for a man
                let full = if t.build.genitals && t.build.sex == Sex::Male { 0.012 } else { 0.0 };
                let hips = dummy.hips.pulled(taut).changed(|y, way, out| {
                    let ahead = smooth(0.75, 0.98, way.y);
                    let closes = ((m.crotch + 0.012 - 0.012 * ahead - y) / 0.075).clamp(0.0, 1.0);
                    (out + body + room + full * ahead * bell(y - m.crotch - 0.02, 0.045)) * (1.0 - closes * closes).sqrt()
                });
                shell.trunk = Some(hips.evened(1).done());
                let leg = dummy.leg.pulled(taut);
                // straight from the thigh to the hem, or close to the calf
                let leg = if tight { leg } else { leg.hung([0.1, 0.055, 0.03][fit as usize]) };
                shell.leg = Some(leg.changed(|_, _, out| out + body + room).evened(2).done());
            }
            Cut::Skirt | Cut::Dress | Cut::Apron => {
                let hem = m.skirt_hem();
                // from the hips down it stands out a little more all the way, as a skirt's cut
                let flare = [0.0, 0.05, 0.14][fit as usize];
                let trunk = dummy.body.taut.clone().hung(if cut == Cut::Dress { taper } else { 0.02 });
                let trunk = trunk.changed(|y, _, out| out + body + room(y, false) * 0.7 + flare * (m.hip - y).clamp(0.0, m.hip - hem));
                shell.trunk = Some(trunk.evened(2).done());
            }
            _ => shell.forms = Some(forms_round(cut, t, m)),
        }
        shell.folds = cut.folds();
        shell
    }

    /// How far inside it a point of somebody's stood `stood` is, m, with its folds or as it'd be without any.
    pub(crate) fn depth(&self, m: &Landmarks, p: Vec3, stood: Stood, folded: bool) -> f32 {
        let left = Vec3::new(p.x.abs(), p.y, p.z);
        if let Some(forms) = &self.forms {
            // it's cut round somebody stood with everything out
            let out = |limb: usize| spread(limb).transform_point3(left).with_x(spread(limb).transform_point3(left).x * p.x.signum());
            let at = if !stood.legs_out && p.y < 0.8 && p.x.abs() < 0.2 { out(4) } else { p };
            return forms.depth(at) + self.cut.ease(self.fit, m, at);
        }
        let mirrored = |way: &Mat4| way.transform_point3(left);
        let side = p.x.signum();
        // no fold's as high as this, so further off than that they're not worth working out
        const NEAR: f32 = 0.045;
        let depth_in = |round: Round, tube: &Tube, at: Vec3| {
            let flat = tube.depth(at);
            if folded && flat.abs() < NEAR { flat + self.lift(round, at, side) } else { flat }
        };
        let mut depth = f32::MIN;
        if let Some(trunk) = &self.trunk {
            depth = depth_in(Round::Trunk, trunk, p);
        }
        if let Some(arm) = &self.arm {
            let at = if stood.arms_out { mirrored(&ARM_DOWN) } else { left };
            depth = joined(depth, depth_in(Round::Arm, arm, at), 0.03);
        }
        if let Some(leg) = &self.leg {
            let at = if stood.legs_out { mirrored(&LEG_IN) } else { left };
            depth = joined(depth, depth_in(Round::Leg, leg, at), 0.055);
        }
        depth
    }

    /// How far its folds lift it at a point of the standing body, m, `side` being which side's arm or leg `p` is on.
    fn lift(&self, round: Round, p: Vec3, side: f32) -> f32 {
        let padded = if self.cut == Cut::Coat { baffles(p) } else { 0.0 };
        padded
            + match round {
                Round::Trunk if self.folds.trunk > 0.0 => trunk_folds(p) * self.folds.trunk,
                Round::Arm if self.folds.arm > 0.0 => sleeve_folds(p, side) * self.folds.arm,
                Round::Leg if self.folds.leg > 0.0 => leg_folds(p, side) * self.folds.leg,
                _ => 0.0,
            }
    }
}

/// Somebody's skin as they're stood.
pub(crate) fn skin(t: &Template, stood: Stood) -> &'static Bounded {
    let dummy = Dummy::of(t);
    if stood.legs_out { &dummy.apart } else { &dummy.arms_out }
}

/// Where a point of somebody stood `stood` is once they're standing with everything down.
pub(crate) fn let_down(p: Vec3, stood: Stood) -> Vec3 {
    let left = Vec3::new(p.x.abs(), p.y, p.z);
    // an arm's whatever's nearer to its line than to straight down from the shoulder, and a leg what's under the crotch
    let at = if stood.arms_out && left.x > 0.2 && left.x - 0.18 > (1.43 - p.y) * 0.34 {
        ARM_DOWN.transform_point3(left)
    } else if stood.legs_out && p.y < 0.84 {
        LEG_IN.transform_point3(left)
    } else {
        return p;
    };
    at.with_x(at.x * p.x.signum())
}

impl Cut {
    fn folds(self) -> Folds {
        let folds = |arm: f32, leg: f32, trunk: f32| Folds { arm: arm * 1e-3, leg: leg * 1e-3, trunk: trunk * 1e-3 };
        match self {
            Cut::Shirt | Cut::Blouse => folds(8.0, 0.0, 6.0),
            Cut::TShirt | Cut::Polo | Cut::Uniform => folds(4.0, 0.0, 6.0),
            Cut::Dress | Cut::Skirt => folds(0.0, 0.0, 5.0),
            Cut::Apron => folds(0.0, 0.0, 2.0),
            Cut::Jumper => folds(9.0, 0.0, 6.0),
            Cut::Hoodie | Cut::Fleece => folds(11.0, 0.0, 8.0),
            Cut::Coat => folds(5.0, 0.0, 3.0),
            Cut::Overcoat => folds(7.0, 0.0, 4.0),
            Cut::Jack => folds(4.0, 0.0, 3.0),
            Cut::Jeans => folds(0.0, 9.0, 0.0),
            Cut::Trousers => folds(0.0, 7.0, 0.0),
            Cut::Leggings | Cut::Hose => folds(0.0, 1.5, 0.0),
            _ => Folds::default(),
        }
    }

    /// What's on the front and back of a vest: a plate each side, and pouches for magazines under the front one, m out.
    fn kit(y: f32, way: Vec2, out: f32) -> f32 {
        let (x, z) = (way.x * out, way.y * out);
        let within = |at: f32, from: f32, to: f32, soft: f32| smooth(from - soft, from, at) * (1.0 - smooth(to, to + soft, at));
        let plate = within(x.abs(), -1.0, 0.125, 0.012) * within(y, 1.12, 1.4, 0.015) * smooth(0.02, 0.05, z.abs());
        let pouch = |middle: f32, wide: f32, from: f32, to: f32| within(x, middle - wide, middle + wide, 0.006) * within(y, from, to, 0.008);
        let pouches = if z > 0.0 { [-0.085, 0.0, 0.085].map(|x| pouch(x, 0.036, 1.1, 1.215)).into_iter().fold(0.0, f32::max) * 0.032 } else { 0.0 };
        let radio = if z > 0.0 { pouch(0.1, 0.028, 1.25, 1.37) * 0.028 } else { 0.0 };
        0.018 * plate + pouches.max(radio)
    }
}

/// The round top of a fold and the sharp bottom between two, one to each whole number of `t`, 0 to about 0.8.
fn crest(t: f32) -> f32 {
    ((PI * t).sin().powi(2) + 0.04).sqrt() - 0.2
}

fn bell(off: f32, wide: f32) -> f32 {
    (-(off / wide) * (off / wide)).exp()
}

/// Folds that fan out from a point something's pulled from, `off` from it.
fn fan(off: Vec2, turns: f32, wander: f32, reach: f32) -> f32 {
    let far = off.length();
    crest(off.y.atan2(off.x) * turns + 0.3 * (far * 38.0 + wander).sin()) * smooth(0.02, 0.09, far) * bell(far, reach)
}

/// A sleeve buckles in the bend of the elbow and stacks up over the cuff, and slants round the arm between.
fn sleeve_folds(p: Vec3, side: f32) -> f32 {
    let d = Vec2::new(p.x.abs() - 0.2, p.z).normalize_or(Vec2::X);
    let bend = bell(p.y - 1.15, 0.09) * (0.55 + 0.45 * d.y);
    let stack = bell(p.y - 0.95, 0.05);
    let short = p.y * 19.0 + 0.5 * d.x + 0.35 * d.y + 0.35 * (p.y * 31.0 + 2.1 * d.x + side * 1.7).sin();
    let long = p.y * 12.0 - 0.9 * d.x + 0.5 * d.y + 0.5 * (p.y * 17.0 + side * 2.3 + 1.3 * d.y).sin();
    crest(short) * (0.9 * bend + 0.7 * stack) + crest(long) * (0.3 + 0.2 * bend)
}

/// A leg creases behind the knee, breaks over the shoe, and is pulled up into the crotch.
fn leg_folds(p: Vec3, side: f32) -> f32 {
    let d = Vec2::new(p.x.abs() - 0.09, p.z).normalize_or(Vec2::X);
    let behind = bell(p.y - 0.49, 0.07) * (0.4 - 0.6 * d.y).max(0.0);
    let stack = bell(p.y - 0.075, 0.08);
    let short = p.y * 22.0 + 0.5 * d.x + 0.4 * d.y + 0.4 * (p.y * 27.0 + 2.0 * d.x + side * 1.9).sin();
    let long = p.y * 8.5 - 0.8 * d.x - 0.5 * d.y + 0.5 * (p.y * 11.0 + side * 2.7).sin();
    crest(short) * (0.9 * behind + 0.8 * stack + 0.25 * bell(p.y - 0.44, 0.06)) + crest(long) * 0.3 + 0.9 * fan(Vec2::new(p.x.abs() - 0.004, p.y - 0.862), 1.9, side, 0.12)
}

/// A top's pulled from the armpits, bags over the waist and falls in folds to its hem.
fn trunk_folds(p: Vec3) -> f32 {
    let round = p.x.atan2(p.z);
    let low = 1.0 - smooth(0.86, 1.2, p.y);
    let falls = crest(round / TAU * 10.0 + 0.3 * (p.y * 9.0 + 2.0 * round).sin()) * low;
    let slump = crest(p.y * 13.0 + 0.9 * (round + 0.7).sin() + 0.35 * (3.0 * round + p.y * 8.0).sin()) * bell(p.y - 1.04, 0.12);
    0.8 * fan(Vec2::new(0.185 - p.x.abs(), p.y - 1.33), 1.5, p.x.signum() + p.z * 9.0, 0.11) + 0.35 * falls + 0.45 * slump
}

/// How far apart the seams across a padded coat are, m, and how far it puffs up between them.
const BAFFLE: f32 = 0.078;
const PUFF: f32 = 0.014;

fn baffles(p: Vec3) -> f32 {
    let t = 2.0 * (p.y / BAFFLE).rem_euclid(1.0) - 1.0;
    PUFF * ((1.0 - t * t).max(0.0).sqrt() - 0.7)
}

/// Whether a form of the body's outline is a finger, a toe or part of a face, which cloth doesn't follow.
fn small(form: &Form) -> bool {
    match *form {
        Form::Cone { ra, rb, .. } => ra.max(rb) < 0.0128,
        // or the areola, a disc 2 mm thick that stood up from a breast as a dome under cloth
        Form::Ellipsoid { radii, .. } => radii.max_element() < 0.016 || radii.min_element() < 0.005,
    }
}

/// What a small, close garment is cut round, stood with the arms and legs out: the build's outline, less what cloth doesn't
/// follow, and what the cut adds.
fn forms_round(cut: Cut, t: &Template, m: &Landmarks) -> Bounded {
    // cloth doesn't follow every muscle, nor fingers, toes or a face
    let smooth = |&(form, blend): &(Form, f32)| (form, blend.max(0.03));
    let wanted = |form: &Form| {
        let at = flesh::center_of(form);
        !small(form) && at.y < 1.53 && !(cut == Cut::Bra && at.x.abs() > m.arm_axis - 0.03 && at.y > m.knee) && !(cut == Cut::Socks && at.y > 0.4)
    };
    let mut round: Vec<(Form, f32)> = t.apart.outline.iter().filter(|(form, _)| wanted(form)).map(smooth).collect();
    if matches!(cut, Cut::Shoes | Cut::Trainers | Cut::Boots | Cut::Socks) {
        for side in [4, 10] {
            let place = spread(side);
            let turned = place.to_scale_rotation_translation().1;
            let at = |x: f32, y: f32, z: f32| place.transform_point3(Vec3::new(if side == 4 { x } else { -x }, y, z));
            // the sole and heel, then a toe box with room for all five
            round.push((Form::Cone { a: at(0.09, 0.03, -0.035), b: at(0.094, 0.02, 0.1), ra: 0.034, rb: 0.024 }, 0.03));
            round.push((Form::Ellipsoid { center: at(0.095, 0.0175, 0.118), radii: Vec3::new(0.043, 0.0205, 0.05), rotation: turned }, 0.02));
            round.push((Form::Cone { a: at(0.066, 0.0185, 0.135), b: at(0.0685, 0.0145, 0.187), ra: 0.0165, rb: 0.0145 }, 0.012));
            round.push((Form::Ellipsoid { center: at(0.083, 0.0155, 0.152), radii: Vec3::new(0.033, 0.0175, 0.046), rotation: turned }, 0.02));
            if cut != Cut::Socks {
                // stiff over the toes and straight up from them to the laces, where a foot dips
                let high = if cut == Cut::Trainers { 0.004 } else { 0.0 };
                round.push((Form::Ellipsoid { center: at(0.084, 0.024 + high, 0.142), radii: Vec3::new(0.039, 0.021, 0.06), rotation: turned }, 0.03));
                round.push((Form::Cone { a: at(0.089, 0.045 + high, 0.1), b: at(0.09, 0.075 + high, 0.035), ra: 0.028, rb: 0.034 }, 0.03));
                round.push((Form::Cone { a: at(0.09, 0.028, -0.028), b: at(0.09, 0.085, -0.02), ra: 0.037, rb: 0.036 }, 0.03));
            }
        }
    }
    Bounded::new(&Anatomy { outline: round, fat: Vec::new(), parts: Vec::new() })
}

/// What's added to `Vertex::edge` for what's sewn onto a garment, so the shader can tell a collar or a sole from the cloth it's
/// on. A garment's own edges are looked for no further in than half of the first.
const COLLAR: f32 = 0.5;
const SOLE: f32 = 1.0;
const FURTHEST_IN: f32 = 0.25;

/// Turns the edges of a garment under and sews on what isn't cut in one with it: its collar, its hood, its soles. Gives which of
/// the triangles are what's turned under.
pub(crate) fn finish(t: &Template, m: &Landmarks, garment: &Garment, vertices: &mut Vec<Vertex>, triangles: &mut Vec<[u32; 3]>) -> std::ops::Range<usize> {
    let shell = Shell::of(t, garment.cut, garment.fit);
    let rims = rims(triangles);
    if garment.cut == Cut::Vest {
        rims.iter().for_each(|rim| run_true(rim, vertices));
    }
    let height = |rim: &[u32]| rim.iter().map(|&i| place(&vertices[i as usize]).y).sum::<f32>() / rim.len() as f32;
    let line: Vec<Vertex> = rims.iter().filter(|rim| height(rim) > m.armpit).max_by(|a, b| height(a).total_cmp(&height(b))).map(|rim| rim.iter().map(|&i| vertices[i as usize]).collect()).unwrap_or_default();
    // how far each point is from an edge as the cloth lies, a cuff's being none of the hip's it hangs beside
    let arm = |v: &Vertex| matches!(v.segment, 7..=9 | 13..=15);
    let edges: [Vec<Vec3>; 2] = [false, true].map(|on_arm| rims.iter().flatten().map(|&i| &vertices[i as usize]).filter(|v| arm(v) == on_arm).map(place).collect());
    vertices.par_iter_mut().for_each(|v| {
        let at = place(v);
        let nearest = edges[arm(v) as usize].iter().map(|on| on.distance_squared(at)).fold(f32::MAX, f32::min);
        v.edge = nearest.sqrt().min(FURTHEST_IN);
    });
    let neck = Neck { t, m, shell, line };
    let cloth = triangles.len();
    turn_under(garment, &rims, vertices, triangles);
    let turned = cloth..triangles.len();
    let more = match garment.cut {
        Cut::Shirt => folded_collar(&neck, 26, 0.032, 0.046, 0.026),
        Cut::Polo | Cut::Uniform => folded_collar(&neck, 38, 0.024, 0.044, 0.018),
        Cut::Coat => stood_collar(&neck, 0.058, 0.017),
        Cut::Overcoat => lapels(&neck),
        Cut::Fleece => stood_collar(&neck, 0.05, 0.006),
        Cut::Hoodie => hood(&neck),
        Cut::Shoes => soles(vertices, [0.02, 0.011]),
        Cut::Trainers => soles(vertices, [0.036, 0.024]),
        Cut::Boots => soles(vertices, [0.03, 0.022]),
        _ => return turned,
    };
    let base = vertices.len() as u32;
    vertices.extend(more.0);
    triangles.extend(more.1.into_iter().map(|t| t.map(|i| i + base)));
    turned
}

fn place(v: &Vertex) -> Vec3 {
    v.rest + v.off
}

/// The edges of some triangles, each all the way round in the order they run.
pub(crate) fn rims(triangles: &[[u32; 3]]) -> Vec<Vec<u32>> {
    let mut sides: HashMap<(u32, u32), ()> = HashMap::default();
    let each = |t: &[u32; 3]| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])];
    sides.extend(triangles.iter().flat_map(each).map(|side| (side, ())));
    // two of them can touch at a point, which leads on to both
    let mut next: HashMap<u32, Vec<u32>> = HashMap::default();
    let mut open: Vec<u32> = Vec::new();
    for (a, b) in triangles.iter().flat_map(each).filter(|&(a, b)| !sides.contains_key(&(b, a))) {
        next.entry(a).or_default().push(b);
        open.push(a);
    }
    let mut rims = Vec::new();
    for from in open {
        let mut rim = Vec::new();
        let mut at = from;
        while let Some(on) = next.get_mut(&at).and_then(Vec::pop) {
            rim.push(at);
            at = on;
        }
        if rim.len() > 5 && at == from {
            rims.push(rim);
        }
    }
    rims
}

/// Evens out an edge along its length without drawing it in: each point of it was moved clear of what's under it by itself, and
/// what's stiff doesn't follow that in and out.
fn run_true(rim: &[u32], vertices: &mut [Vertex]) {
    let n = rim.len();
    let mut at: Vec<Vec3> = rim.iter().map(|&i| place(&vertices[i as usize])).collect();
    // in towards the middle of the points either side and then a little further back out, which leaves what's long and takes what's short
    for by in [0.5, -0.52].into_iter().cycle().take(32) {
        at = (0..n).map(|k| at[k] + ((at[(k + 1) % n] + at[(k + n - 1) % n]) * 0.5 - at[k]) * by).collect();
    }
    for (&i, at) in rim.iter().zip(at) {
        let v = &mut vertices[i as usize];
        v.off = at - v.rest;
    }
}

/// Cloth has a thickness: past its edge it turns under and goes back up a centimeter inside.
fn turn_under(garment: &Garment, rims: &[Vec<u32>], vertices: &mut Vec<Vertex>, triangles: &mut Vec<[u32; 3]>) {
    let thick: f32 = match garment.cut {
        Cut::Coat => 0.009,
        Cut::Overcoat => 0.005,
        Cut::Vest => 0.012,
        Cut::Jack => 0.008,
        Cut::Jumper | Cut::Hoodie | Cut::Fleece => 0.004,
        Cut::Jeans | Cut::Shoes | Cut::Trainers | Cut::Boots => 0.003,
        _ => 0.0016,
    };
    // every point of what swings costs something every frame, and it's thin
    if garment.loose() {
        return;
    }
    for rim in rims {
        let corners: Vec<Vertex> = rim.iter().map(|&i| vertices[i as usize]).collect();
        let n = corners.len();
        let base = vertices.len() as u32;
        // as thick as there's room for, and that evened out along it, or a thick edge goes in and out
        let room: Vec<f32> = corners.iter().map(|v| thick.min(v.off.dot(v.normal) * 0.7).max(0.0005)).collect();
        let reach = if thick > 0.005 { 4 } else { 0 };
        for (k, v) in corners.iter().enumerate() {
            let along = place(&corners[(k + 1) % n]) - place(&corners[(k + n - 1) % n]);
            let away = along.cross(v.normal).normalize_or_zero();
            let deep = (0..=2 * reach).map(|j| room[(k + n * reach + j - reach) % n]).sum::<f32>() / (2 * reach + 1) as f32;
            vertices.push(sewn(*v, v.off + away * deep * 0.4 - v.normal * deep * 0.5, away, 0.0));
            vertices.push(sewn(*v, v.off - away * 0.01 - v.normal * deep, -v.normal, 0.0));
        }
        for k in 0..n as u32 {
            let on = (k + 1) % n as u32;
            let (a, b) = (rim[k as usize], rim[on as usize]);
            let [c, d, e, f] = [base + 2 * k, base + 2 * on, base + 2 * k + 1, base + 2 * on + 1];
            triangles.extend([[b, a, c], [b, c, d], [d, c, e], [d, e, f]]);
        }
    }
}

/// A point of cloth that goes with `on`, `off` from the skin that's on.
fn sewn(mut on: Vertex, off: Vec3, normal: Vec3, edge: f32) -> Vertex {
    (on.off, on.normal, on.edge) = (off, normal, edge);
    on
}

type Sheet = (Vec<Vertex>, Vec<[u32; 3]>);

/// A sheet of `rows` points across and as many down as `points` has, each facing the way the sheet does there.
fn sheet(mut points: Vec<Vertex>, rows: usize) -> Sheet {
    let columns = points.len() / rows;
    let at = |c: usize, r: usize| (c * rows + r) as u32;
    let mut triangles = Vec::with_capacity(columns * rows * 2);
    for c in 0..columns - 1 {
        for r in 0..rows - 1 {
            triangles.extend([[at(c, r), at(c + 1, r), at(c + 1, r + 1)], [at(c, r), at(c + 1, r + 1), at(c, r + 1)]]);
        }
    }
    for t in &triangles {
        let [a, b, c] = t.map(|i| place(&points[i as usize]));
        let normal = (b - a).cross(c - a);
        t.iter().for_each(|&i| points[i as usize].normal += normal);
    }
    points.iter_mut().for_each(|v| v.normal = v.normal.normalize_or(Vec3::Y));
    (points, triangles)
}

/// The way round the neck a point is: 0 behind and half a turn in front, to the left and right.
fn round_neck(m: &Landmarks, p: Vec3) -> f32 {
    p.x.atan2(m.neck_z - p.z)
}

/// A point of a neckline that way round, between the ones that are there.
fn on_neckline(m: &Landmarks, neck: &[Vertex], round: f32) -> Vertex {
    let ways: Vec<f32> = neck.iter().map(|v| round_neck(m, place(v))).collect();
    let ahead = |way: f32| (way - round).rem_euclid(TAU);
    let after = (0..neck.len()).min_by(|&a, &b| ahead(ways[a]).total_cmp(&ahead(ways[b]))).unwrap();
    let before = (0..neck.len()).max_by(|&a, &b| ahead(ways[a]).total_cmp(&ahead(ways[b]))).unwrap();
    let (on, back) = (ahead(ways[after]), TAU - ahead(ways[before]));
    neck[before].between(&neck[after], back / (back + on).max(1e-5))
}

/// What's sewn round a neckline is made of strips up from it, side by side round the neck: the points of each, and how far
/// from its edges each is.
type Strip = Vec<(Vec3, f32)>;

/// Somebody's neck and shoulders with a garment on, for something to be sewn round them.
struct Neck<'a> {
    t: &'a Template,
    m: &'a Landmarks,
    shell: &'a Shell,
    line: Vec<Vertex>,
}

impl Neck<'_> {
    /// `across` strips from one side of the front to the other, `gap` radians short of meeting there, each hanging where the
    /// neckline does. `strip` is given where it starts, which way's out, and how near the front it is, 0 to 1.
    fn sewn(&self, across: usize, gap: f32, strip: impl Fn(Vec3, Vec3, f32) -> Strip) -> Sheet {
        if self.line.len() < 8 {
            return Default::default();
        }
        let (mut points, mut rows) = (Vec::new(), 0);
        for c in 0..across {
            let round = (c as f32 / (across - 1) as f32 * 2.0 - 1.0) * (PI - gap);
            let on = on_neckline(self.m, &self.line, round);
            let out = Vec3::new(round.sin(), 0.0, -round.cos());
            let strip = strip(place(&on), out, round.abs() / (PI - gap));
            rows = strip.len();
            // its ends in front are edges too
            let beside = ((PI - gap) - round.abs()) * 0.08;
            points.extend(strip.into_iter().map(|(p, edge)| sewn(on, p - on.rest, Vec3::ZERO, COLLAR + edge.min(beside).clamp(0.0, FURTHEST_IN))));
        }
        sheet(points, rows)
    }

    /// Drawn in along `out` to within `clear` of the neck, `how` much of the way.
    fn close(&self, p: Vec3, out: Vec3, clear: f32, how: f32) -> Vec3 {
        let gap = -self.t.quick.depth(p) - clear;
        p - out * if gap > 0.0 { gap * how } else { gap }
    }

    /// `far` on from `p` the way `way` goes, or along whatever's in the way of that, `clear` off the shoulders and the back.
    fn over(&self, p: Vec3, way: Vec3, far: f32, clear: f32) -> Vec3 {
        let inside = |p: Vec3| self.shell.depth(self.m, p, Stood::STANDING, false).max(self.t.quick.depth(p) + 0.003);
        let out = |p: Vec3| Vec3::from_array(Vec3::AXES.map(|axis| inside(p - axis * 0.004) - inside(p + axis * 0.004))).normalize_or(Vec3::Y);
        let mut way = way;
        if inside(p) + clear > -0.004 {
            let up = out(p);
            way = (way - up * way.dot(up).min(0.0)).normalize_or(way);
        }
        let mut to = p + way * far;
        for _ in 0..3 {
            let deep = inside(to) + clear;
            if deep <= 0.0 {
                break;
            }
            to += out(to) * deep;
        }
        to
    }
}

/// A band `stand` high stood up round the neck, and a fall `long` turned down over it, `points` longer at the front.
fn folded_collar(neck: &Neck, across: usize, stand: f32, long: f32, points: f32) -> Sheet {
    const FALLS: usize = 4;
    neck.sewn(across, 0.1, |from, out, front| {
        let long = long + points * smooth(0.55, 1.0, front);
        let stand = stand * (1.0 - 0.25 * smooth(0.6, 1.0, front));
        let top = neck.close(from + Vec3::Y * stand, out, 0.007, 0.9);
        let mut strip = vec![(from - Vec3::Y * 0.004, long), (from.lerp(top, 0.55) - out * 0.001, long), (top, long), (top + out * 0.002 + Vec3::Y * 0.003, long)];
        let mut at = top + out * 0.006;
        strip.push((at, long * 0.98));
        // it opens out towards its points
        let way = (out * (0.35 + 0.25 * front) - Vec3::Y).normalize();
        for k in 1..=FALLS {
            at = neck.over(at, way, long / FALLS as f32, 0.003);
            strip.push((at, long * (1.0 - k as f32 / FALLS as f32)));
        }
        let under = at - way * 0.006 - out * 0.001 - Vec3::Y * 0.001;
        strip.push((under, 0.0));
        strip
    })
}

/// A coat's collar turned down behind, and its fronts folded back over the chest from where it's buttoned, with a notch where
/// one's sewn to the other.
fn lapels(neck: &Neck) -> Sheet {
    const FALLS: usize = 6;
    neck.sewn(72, 0.015, |from, out, front| {
        // up the front edge from the top button, and round behind the neck
        let lapel = smooth(0.66, 0.74, front);
        let up = ((from.y - neck.m.bust + 0.1) / (neck.m.neck_front - neck.m.bust + 0.1)).clamp(0.0, 1.0);
        let notch = 1.0 - 0.55 * bell(up - 0.8, 0.035) * lapel;
        let wide = (0.05 + (0.01 + 0.055 * smooth(0.0, 0.75, up) - 0.05) * lapel) * notch;
        let stand = 0.028 * (1.0 - smooth(0.5, 0.8, front));
        let top = neck.close(from + Vec3::Y * (stand + 0.002), out, 0.01, 0.8 * (1.0 - lapel));
        let side = Vec3::new(from.x.signum(), 0.2, 0.0);
        let way = (out * 0.45 - Vec3::Y).lerp(side, lapel).normalize();
        let mut strip = vec![(from - Vec3::Y * 0.004 * (1.0 - lapel), wide), (from.lerp(top, 0.5), wide), (top, wide)];
        let mut at = top + (out * 0.006 + Vec3::Y * 0.001).lerp(Vec3::Z * 0.007, lapel);
        strip.push((at, wide));
        for k in 1..=FALLS {
            at = neck.over(at, way, wide / FALLS as f32, 0.0055);
            strip.push((at, wide * (1.0 - k as f32 / FALLS as f32)));
        }
        strip.push((at - way * 0.006 - out * 0.002, 0.0));
        strip
    })
}

/// A collar stood up all the way round, `thick` through.
fn stood_collar(neck: &Neck, high: f32, thick: f32) -> Sheet {
    neck.sewn(38, 0.07, |from, out, front| {
        // zipped to under the chin, where it opens a little
        let high = high * (1.0 - 0.22 * smooth(0.75, 1.0, front));
        let top = neck.close(from + Vec3::Y * high, out, 0.009, 0.75);
        let lean = top - from;
        let up = |share: f32| from + lean * share;
        let round = |share: f32, thick: f32| up(share) + out * thick;
        vec![
            (up(-0.1), high),
            (up(0.4), high * 0.6),
            (up(0.85), 0.01),
            (round(1.0, thick * 0.25), 0.003),
            (round(1.0, thick * 0.75), 0.003),
            (round(0.88, thick), 0.01),
            (round(0.5, thick * 1.2), high * 0.5),
            (round(0.12, thick * 1.05), high * 0.88),
            (round(-0.12, thick * 0.5), high),
        ]
    })
}

/// A hood thrown back: a roll round the neck, open at the top, that lies down the back in a bag.
fn hood(neck: &Neck) -> Sheet {
    const DOWN: usize = 9;
    neck.sewn(44, 0.05, |from, out, front| {
        let behind = 1.0 - smooth(0.05, 0.85, front);
        // over the collarbones it's no more than its own edge folded back
        let full = 0.35 + 0.65 * (1.0 - smooth(0.6, 1.0, front));
        let up = |out_by: f32, by: f32| from + (out * out_by + Vec3::Y * by) * full;
        let rolled = [(0.0, -0.004), (0.0, 0.018), (0.003, 0.034), (0.011, 0.041), (0.02, 0.036), (0.025, 0.029), (0.033, 0.034), (0.042, 0.032)];
        let mut strip: Strip = rolled.iter().map(|&(o, y)| (up(o, y), 0.05)).collect();
        for (k, point) in strip.iter_mut().enumerate().take(4) {
            point.0 = neck.close(point.0, out, 0.008 + 0.003 * k as f32, 0.6);
        }
        let long = 0.045 + 0.2 * behind;
        let mut at = strip.last().unwrap().0;
        for k in 1..=DOWN {
            let s = k as f32 / DOWN as f32;
            let way = (out * 0.75 * (1.0 - s) - Vec3::Y).normalize();
            // full below the roll, then flat at the bottom
            let bulge = (0.01 + 0.03 * behind) * (1.0 - s * s) + 0.004;
            at = neck.over(at, way, long / DOWN as f32, bulge);
            strip.push((at, (0.06 * (1.0 - s)).min(0.05)));
        }
        strip.push((at - out * 0.01 + Vec3::Y * 0.012, 0.0));
        strip
    })
}

/// A sole round the bottom of each shoe, this high at the heel and at the toe.
fn soles(vertices: &[Vertex], [heel, toe]: [f32; 2]) -> Sheet {
    const ROUND: usize = 44;
    let mut both: Sheet = Default::default();
    for (side, segment) in [(1.0, 6), (-1.0, 12)] {
        let middle = Vec2::new(0.09 * side, 0.06);
        // the outline of the shoe low down, and the point of it nearest each way round
        let low: Vec<(Vec2, Vertex)> = vertices.iter().filter(|v| v.segment == segment && place(v).y < 0.035).map(|v| (Vec2::new(place(v).x, place(v).z) - middle, *v)).collect();
        if low.len() < ROUND {
            return both;
        }
        let ways: [Vec2; ROUND] = std::array::from_fn(|k| Vec2::from((k as f32 / ROUND as f32 * TAU).sin_cos()));
        let widest = |way: Vec2| low.iter().map(|(p, _)| p.dot(way)).fold(0.0, f32::max);
        let reaches: Vec<(Vec2, f32)> = (0..90).map(|k| Vec2::from((k as f32 / 90.0 * TAU).sin_cos())).map(|way| (way, widest(way))).collect();
        // straight out as far as every line drawn round it lets it be
        let far = ways.map(|way| reaches.iter().filter(|(line, _)| line.dot(way) > 0.05).map(|(line, reach)| reach / line.dot(way)).fold(f32::MAX, f32::min));
        let nearest: [Vertex; ROUND] = std::array::from_fn(|k| low.iter().min_by(|a, b| a.0.distance_squared(ways[k] * far[k]).total_cmp(&b.0.distance_squared(ways[k] * far[k]))).unwrap().1);
        let mut points = Vec::new();
        // round to where it began, wound so that it faces out
        for k in 0..=ROUND {
            let k = k % ROUND;
            let on = nearest[k];
            let out = Vec3::new(ways[k].x, 0.0, ways[k].y);
            let foot = Vec3::new(middle.x, 0.0, middle.y) + out * far[k];
            let back = smooth(0.1, -0.02, foot.z);
            let spring = 0.006 * smooth(0.13, 0.2, foot.z);
            let high = toe + (heel - toe) * back + spring;
            for (by, up) in [(-0.008, high + 0.001), (0.001, high), (0.0024, high * 0.62), (0.0018, high * 0.25), (0.0, 0.0), (-0.014, -0.002 + spring), (-far[k], -0.002 + spring)] {
                let p = foot + out * by + Vec3::Y * up;
                let mut point = sewn(on, p - on.rest, Vec3::ZERO, SOLE);
                (point.piece, point.blend) = (segment, Blend::default());
                points.push(point);
            }
        }
        let (more, joined) = sheet(points, 7);
        let base = both.0.len() as u32;
        both.0.extend(more);
        both.1.extend(joined.into_iter().map(|t| t.map(|i| i + base)));
    }
    both
}
