//! Clothes as cloth: each garment is cut round the standing body with room in it, then hangs from whoever wears it.
//! Every point of a loose one swings and falls by itself, held by the threads to the next ones and never further
//! from where it was cut to sit than it has slack for, and it can't go into the skin under it. That's enough to
//! hang, sway and fold, and it can't tangle. Wounds go through it the same as through skin.

use crate::carve::{Carve, way_out};
use crate::build::Build;
use crate::cloth::{Cut, Fit, Garment};
use crate::context::ObjectId;
use crate::flesh::{self, Blend, Flesh, Template, Vertex, VertexBins};
use crate::landmarks::Landmarks;
use crate::tailor::{self, Shell, Stood};
use glam::{Mat4, Vec3};
use glengine_render::{Bounded, Material, MeshData};
use rayon::prelude::*;
use glengine_physics::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

/// The grid garments that swing are cut from, every point of which is worked out by itself, and a finer one for those that
/// go with the skin, where it's only more triangles and the folds are truer.
const CLOTH_CELL: f32 = 0.0195;
const CLOSE_CELL: f32 = 0.0125;
/// What the grid garments are cut from has beyond the body's, m: a loose fit stands 2.8 cm off it (RESEARCH.md, Builds, 9,
/// 17.5 cm of ease over 2π), a coat's wadding and folds 3 more, and each layer under it adds the cloth between, so 9 cm. A
/// fat body's seat reached past the grid without it, and the back of whatever was worn over it was cut off flat.
const CLOTH_ROOM: f32 = 0.09;
/// Threads give a little pulled and hardly push at all.
const SQUASHED: f32 = 0.25;

/// A garment cut for the 1.75 m standing body, the same for everyone.
struct Pattern {
    vertices: Arc<Vec<Vertex>>,
    triangles: Arc<Vec<[u32; 3]>>,
    /// Which of those are turned under at its edges.
    turned: std::ops::Range<usize>,
    /// What it is from further off (see `worn`).
    from_afar: OnceLock<Piece>,
    /// Found by where they are, for blood that lands on it: a tenth of a second's work for an outfit, once.
    stains: Arc<VertexBins>,
}

/// How far past the edge of what's under it a layer starts to stand clear of it, m, so that edge doesn't push through.
const LAYER_EDGE: f32 = 0.015;

/// How much of its clearance a layer has `within` the edge of the one under it (negative outside): all of it at the edge,
/// none `LAYER_EDGE` beyond.
fn felt(within: f32, edge: f32) -> f32 {
    ((within + edge) / edge).clamp(0.0, 1.0)
}

/// The same for what hangs over a waistband, which it's held out by from well above: it doesn't step out over it.
const WAIST_EDGE: f32 = 0.09;

/// A garment and its shape by itself.
type Layer = (Garment, &'static Shell);

fn layers_of(t: &Template, garments: &[Garment]) -> Vec<Layer> {
    garments.iter().map(|&g| (g, Shell::of(t, g.cut, g.fit))).collect()
}

/// How far up somebody the bottom of a shirt can ride, m, however far out it swings: it lies on what's under it, and whoever was
/// folded up on the floor had theirs round their ribs.
const RIDES_UP: f32 = 0.02;
/// A bound for how far a garment can swing, m, where there's nothing over it to stop it.
const NO_LIMIT: f32 = 0.2;

/// Which segment of the standing body a point is in, near enough to tell where a garment is. The arm hangs against the
/// hip, and a skirt reaches 18 cm out from the middle of it, so only what's past 1 cm beyond the arm's axis is taken
/// for the arm.
fn segment_at(m: &Landmarks, p: Vec3) -> usize {
    if p.x.abs() > m.arm_axis + 0.01 && p.y > m.crotch {
        7
    } else if p.y > m.neck_front {
        3
    } else if p.y < m.knee {
        5
    } else {
        0
    }
}

/// How far inside the last of `layers`, put on in order, a point of somebody stood `stood` is, m, with the folds in it or
/// without: inside its own cut, or inside a sheet of cloth's thickness clear of whatever it lies over there.
fn laid(layers: &[Layer], m: &Landmarks, p: Vec3, stood: Stood, folded: bool) -> f32 {
    let Some(((top, shell), below)) = layers.split_last() else { return f32::MIN };
    let own = shell.depth(m, p, stood, folded);
    // well inside it nothing under it matters, and nothing under it holds it out as far as this
    if !(-0.1..0.05).contains(&own) {
        return own;
    }
    let mut surface = own;
    let at = tailor::let_down(p, stood);
    for (k, (under, _)) in below.iter().enumerate().filter(|(_, (under, _))| under.cut.layer() < top.cut.layer()) {
        let within = under.cut.covers(m, segment_at(m, at), at);
        let edge = if top.cut.round_both_legs() && !under.cut.round_both_legs() && at.y > m.hip { WAIST_EDGE } else { LAYER_EDGE };
        if within > -edge {
            // a sheet of each, so half the thickness of both lies between them
            let clear = (under.fabric.thickness + top.fabric.thickness) * 0.5 + 0.002;
            let over_it = laid(&below[..=k], m, p, stood, folded) + clear;
            let much = felt(within, edge);
            surface += (over_it - own).max(0.0) * much * much * (3.0 - 2.0 * much);
        }
    }
    surface
}

impl Cut {
    /// How far one that's cut round the body's own forms stands off them, m.
    pub(crate) fn ease(self, fit: Fit, m: &Landmarks, p: Vec3) -> f32 {
        match self {
            Cut::Shoes | Cut::Boots => 0.004,
            Cut::Trainers => 0.0055,
            _ => fit.standoff(m, p.y, p.x.abs() > 0.2),
        }
    }

    /// Where its sleeves end, if it has any.
    pub(crate) fn cuff(self, m: &Landmarks) -> Option<f32> {
        match self {
            Cut::Shirt | Cut::Jumper | Cut::Fleece => Some(m.shirt_cuff),
            Cut::Hoodie | Cut::Coat | Cut::Overcoat => Some(m.shirt_cuff - 0.012),
            Cut::Jack => Some(m.jack_cuff),
            Cut::TShirt | Cut::Polo | Cut::Uniform => Some(m.sleeve_end()),
            Cut::Blouse => Some(m.blouse_cuff()),
            _ => None,
        }
    }

    /// Where it ends at the bottom.
    pub(crate) fn hem(self, m: &Landmarks) -> f32 {
        match self {
            Cut::Shirt => m.shirt_hem,
            Cut::Jack | Cut::Boxers | Cut::Overcoat => m.jack_hem,
            Cut::TShirt | Cut::Polo | Cut::Uniform => m.tee_hem(),
            Cut::Blouse => m.hip,
            Cut::Jumper | Cut::Fleece => m.tee_hem() - 0.01,
            Cut::Hoodie => m.crotch + 0.02,
            Cut::Coat => m.crotch - 0.05,
            Cut::Vest => m.waist - 0.1,
            Cut::Apron | Cut::Skirt | Cut::Dress => m.skirt_hem(),
            Cut::Trousers => m.trouser_hem - 0.015,
            Cut::Jeans => m.trouser_hem - 0.02,
            Cut::Hose | Cut::Leggings => m.hose_hem,
            _ => 0.0,
        }
    }

    /// How far a point has room to move from where it was cut to sit, m: none at a collar, cuff or waistband.
    fn slack(self, m: &Landmarks, segment: usize, p: Vec3) -> f32 {
        let from = |edge: f32, over: f32| ((p.y - edge).abs() / over).min(1.0);
        // held at the cuff, the collar and the shoulder, freest at the hem; `over` is how far up from the hem it's held
        let hangs = |cuff: f32, hem: f32, over: f32| match segment {
            // a sleeve hangs from the shoulder, so it can't slide down it
            7 | 8 | 9 | 13 | 14 | 15 => 0.004 + (0.02 * from(cuff, 0.06)).min(0.08 * (m.sleeve_top - p.y).max(0.0)),
            _ if p.y > m.yoke => 0.003 + 0.012 * from(m.collar, 0.12),
            _ => 0.013 + 0.036 * (1.0 - ((p.y - hem) / over).clamp(0.0, 1.0)),
        };
        match self {
            Cut::Shirt => hangs(m.sleeve_hold, m.crotch, m.shirt_body),
            Cut::TShirt | Cut::Polo | Cut::Uniform => hangs(m.sleeve_end(), m.tee_hem(), m.yoke - m.tee_hem()),
            Cut::Blouse => hangs(m.blouse_cuff(), m.hip, m.yoke - m.hip),
            // between the legs a skirt is held by them, so it has half the room a shirt has
            Cut::Dress => 0.5 * hangs(m.sleeve_hold, m.skirt_hem(), m.yoke - m.skirt_hem()),
            Cut::Skirt => 0.5 * hangs(m.sleeve_hold, m.skirt_hem(), m.waist - m.skirt_hem()),
            Cut::Jack => 0.007,
            _ => 0.0,
        }
    }

    /// How far inside its edges a point of a segment is; negative where there's none of it.
    fn covers(self, m: &Landmarks, segment: usize, p: Vec3) -> f32 {
        let arm = matches!(segment, 7..=9 | 13..=15);
        // a hole round the neck, higher in front by `slope` of how far forward, or dipping `dip` times that in front. Its corners are rounded off over a few
        // centimeters: where the round of the neck met the level top at the side, a point of cloth ran up the neck
        let smooth_min = |a: f32, b: f32| {
            let h = (0.03 - (a - b).abs()).max(0.0) / 0.03;
            a.min(b) - h * h * 0.03 * 0.25
        };
        // over the shoulders it's cut straight down, at `radius` out: level, it only grazed them, and its edge came out in points
        // but under the chin, which is further out than that, there's none of it however far out
        let chin = if p.z > 0.0 { 0.08 * ((p.y - m.neck_front - 0.025) / 0.02).clamp(0.0, 1.0) * ((0.09 - p.x.abs()) / 0.04).clamp(0.0, 1.0) } else { 0.0 };
        let hole = |up: f32, radius: f32| -smooth_min(up + 3.0 * p.x * p.x, -smooth_min(Vec3::new(p.x, 0.0, p.z - m.neck_z).length() - radius - chin, m.neck_top + 0.02 - p.y));
        let neck = |slope: f32, dip: f32| hole(p.y - p.z * slope - m.neck_front + dip * p.z.max(0.0), m.neck_radius + 2.0 * m.arm_extra);
        // a plain round neck rises 0.35 of the way forward; a blouse's and a dress's goes down at 45 degrees in front
        const CREW: (f32, f32) = (0.35, 0.0);
        const SCOOP: (f32, f32) = (0.0, 1.0);
        // no cloth on the arms, the head, or (a leg garment) the chest
        let trunk_only = arm || segment == 3;
        // the leg line of briefs, a plane rising outward from the crotch at `rise` (tan 25 degrees for a man's brief,
        // tan 35 for a woman's, whose leg is cut higher over the wider hip)
        let leg_line = |rise: f32| p.y - (m.crotch + rise * p.x.abs());
        // a round neck close to a neck, higher behind than in front as it is, for a top with a collar sewn on or that's ribbed
        let close = |radius: f32, lower: f32| hole(p.y - m.neck_front - 0.01 + lower + 0.25 * p.z.min(0.0), radius + 2.0 * m.arm_extra);
        // round an arm that comes out of it: the armhole is round the arm's root and the strap is what's left between it and the neck
        let armhole = || {
            let (dx, dy) = ((p.x.abs() - m.armhole_x()) / m.armhole().x, (p.y - m.armhole_y()) / m.armhole().y);
            let hole = ((dx * dx + dy * dy).sqrt() - 1.0) * m.armhole().x;
            hole.min((m.strap_edge() - p.x.abs()).max(m.armhole_y() - p.y))
        };
        let hem = self.hem(m);
        match self {
            _ if arm && self.cuff(m).is_some() => p.y - self.cuff(m).unwrap(),
            // a shirt's tails are longer than its sides
            Cut::Shirt => {
                let side = ((p.x.abs() - 0.09) / 0.07).clamp(0.0, 1.0);
                let tails = hem - 0.012 + 0.045 * side * side;
                if segment == 3 { close(0.086, 0.0) } else { close(0.086, 0.0).min(p.y - tails) }
            }
            Cut::Polo | Cut::Uniform => if segment == 3 { close(0.086, 0.0) } else { close(0.086, 0.0).min(p.y - hem) },
            Cut::Jumper | Cut::Hoodie | Cut::Fleece | Cut::Coat => if segment == 3 { close(0.092, -0.006) } else { close(0.092, -0.006).min(p.y - hem) },
            // open in a V between the lapels
            Cut::Overcoat => {
                let lapels = m.bust - 0.1 + 2.6 * p.x.abs() - p.y + 4.0 * (0.03 - p.z).max(0.0);
                let open = close(0.092, -0.006).min(lapels);
                if segment == 3 { open } else { open.min(p.y - hem) }
            }
            Cut::Jack => neck(CREW.0, CREW.1).min(p.y - hem),
            Cut::TShirt if segment == 3 => neck(CREW.0, CREW.1),
            Cut::TShirt => neck(CREW.0, CREW.1).min(p.y - hem),
            Cut::Blouse if segment == 3 => neck(SCOOP.0, SCOOP.1),
            Cut::Blouse => neck(SCOOP.0, SCOOP.1).min(p.y - hem),
            Cut::Vest if trunk_only => -1.0,
            Cut::Vest => close(0.115, 0.03).min(armhole()).min(p.y - hem),
            // across the chest and round to the sides, with a tie round the waist and a strap over each shoulder down to it behind
            Cut::Apron if trunk_only => -1.0,
            Cut::Apron => {
                let tied = m.waist - 0.05;
                let bib = 0.13 + 0.09 * ((m.bust - 0.02 - p.y) / 0.16).clamp(0.0, 1.0);
                let front = (m.bust + 0.05 - p.y).min(p.y - hem).min(bib - p.x.abs()).min(p.z + 0.02);
                let strap = (0.013 - (p.x.abs() - 0.105).abs()).min(p.y - tied + 0.01);
                front.max(strap).max(0.014 - (p.y - tied).abs())
            }
            Cut::Trousers | Cut::Jeans | Cut::Leggings | Cut::Hose if trunk_only => -1.0,
            // a leg's longer over the heel than over the laces, where it breaks on the shoe
            Cut::Trousers | Cut::Jeans => (m.trouser_top - p.y).min(p.y - hem - 0.45 * (p.z + 0.02).clamp(-0.02, 0.1)),
            Cut::Leggings | Cut::Hose => (m.hose_top - p.y).min(p.y - hem),
            Cut::Shoes | Cut::Trainers | Cut::Boots | Cut::Socks if !matches!(segment, 5 | 6 | 11 | 12) => -1.0,
            Cut::Shoes => m.shoe_top - p.y + (p.z * 0.4).clamp(-0.02, 0.01),
            Cut::Trainers => m.shoe_top + 0.004 - p.y + (p.z * 0.45).clamp(-0.016, 0.02),
            Cut::Boots => m.sock_top() + 0.03 - p.y,
            Cut::Socks => m.sock_top() - p.y,
            Cut::Briefs if trunk_only => -1.0,
            Cut::Briefs => (m.briefs_top() - p.y).min(leg_line(0.47)),
            Cut::Knickers if trunk_only => -1.0,
            Cut::Knickers => (m.briefs_top() - p.y).min(leg_line(0.7)),
            Cut::Boxers if trunk_only => -1.0,
            Cut::Boxers => (m.briefs_top() - p.y).min(p.y - hem),
            Cut::Skirt if trunk_only => -1.0,
            Cut::Skirt => (m.waist - p.y).min(p.y - hem),
            Cut::Dress if segment == 3 => neck(SCOOP.0, SCOOP.1),
            Cut::Dress => neck(SCOOP.0, SCOOP.1).min(armhole()).min(p.y - hem),
            Cut::Bra if trunk_only => -1.0,
            Cut::Bra => {
                // a band round the ribs, a cup rising over each breast, a gore low between them; straps over the shoulders
                let (band, cup) = (m.under_bust + 0.05, m.bust + 0.05);
                let hump = (1.0 - ((p.x.abs() - 0.08) / 0.07).powi(2)).max(0.0) * (p.z / 0.04).clamp(0.0, 1.0);
                let top = band + (cup - band) * hump;
                let strap = 0.008 - (p.x.abs() - m.neck_radius - 0.027 - 2.0 * m.arm_extra).abs();
                (p.y - m.under_bust).min(top - p.y).max(strap.min(p.y - m.under_bust))
            }
        }
    }

    /// Whether it's cut round the legs together, as whatever hangs from the shoulders or the waist is.
    fn round_both_legs(self) -> bool {
        self.cuff(&Landmarks::of(Build::MAN)).is_some() || matches!(self, Cut::Skirt | Cut::Dress | Cut::Apron | Cut::Vest)
    }

    /// How somebody's stood for it to be cut round them.
    fn stood(self) -> Stood {
        Stood { arms_out: true, legs_out: !self.round_both_legs() }
    }

    /// How far inside its edges what's under it can't be seen, m, if it's shut enough all round for that: nobody can see up a
    /// sleeve, but they can up a skirt.
    fn hides(self, fit: Fit) -> Option<f32> {
        match self {
            // one that swings can ride up a hand's breadth on somebody who's down
            _ if self.loose(fit) && !matches!(self, Cut::Skirt | Cut::Dress | Cut::Apron) => Some(0.16),
            Cut::Skirt | Cut::Dress | Cut::Apron | Cut::Vest | Cut::Bra => None,
            Cut::Briefs | Cut::Boxers | Cut::Knickers | Cut::Socks | Cut::Shoes | Cut::Trainers | Cut::Boots => Some(0.025),
            Cut::Trousers | Cut::Jeans | Cut::Leggings | Cut::Hose => Some(0.035),
            _ => Some(0.055),
        }
    }

    /// Whether it swings by itself, instead of being drawn with the skin. Trousers have too little slack for it to show,
    /// a jumper's or a coat's too thick to, and what's cut close to the body goes with it.
    pub(crate) fn loose(self, fit: Fit) -> bool {
        match self {
            Cut::Shirt | Cut::Jack | Cut::Skirt | Cut::Dress => true,
            Cut::TShirt | Cut::Blouse => fit != Fit::Close,
            _ => false,
        }
    }
}

/// What tells one pattern from another: each layer's cut, fit and thickness (the colour doesn't matter).
type PatternKey = Vec<(Cut, Fit, u32)>;

/// A pattern for the last of `layers`, which are put on in order, the first against the skin, cut for `t`'s build.
fn pattern(t: &Template, layers: &[Garment]) -> &'static Pattern {
    let key = key_of(&t.build, layers);
    if let Some(&found) = PATTERNS.lock().unwrap().get(&key) {
        return found;
    }
    // made outside the lock, which would hold every other garment up for as long as it takes
    let made: &'static Pattern = Box::leak(Box::new(Pattern::new(t, layers)));
    PATTERNS.lock().unwrap().entry(key).or_insert(made)
}

static PATTERNS: LazyLock<Mutex<HashMap<(Build, PatternKey), &'static Pattern>>> = LazyLock::new(Default::default);

fn key_of(build: &Build, layers: &[Garment]) -> (Build, PatternKey) {
    (*build, layers.iter().map(|g| (g.cut, g.fit, g.fabric.thickness.to_bits())).collect())
}

/// What the `k`th of `garments` put on in order is cut over, ending with itself. A top's nowhere near a pair of shoes, underwear
/// makes no odds to what's over it, and any trousers do for jeans as far as a coat can tell: cut again for each of those there
/// is, a crowd's clothes took five times as long.
fn layers_to(garments: &[Garment], k: usize) -> Vec<Garment> {
    let own = garments[k];
    let top = own.cut.round_both_legs();
    let over = |g: &&Garment| match g.cut {
        _ if g.cut.layer() >= own.cut.layer() => false,
        Cut::Socks | Cut::Shoes | Cut::Trainers | Cut::Boots => !top,
        Cut::Briefs | Cut::Boxers | Cut::Knickers | Cut::Bra => !top || own.cut == Cut::Dress,
        _ => true,
    };
    let as_seen = |g: &Garment| match g.cut {
        Cut::Trousers | Cut::Jeans | Cut::Leggings | Cut::Hose if top => Garment::new(Cut::Jeans, Vec3::ONE, Fit::Fitted),
        _ => *g,
    };
    garments[..k].iter().filter(over).map(as_seen).chain([own]).collect()
}

/// Whether every pattern `prepare` makes for them has been made.
pub(crate) fn is_prepared(build: &Build, garments: &[Garment]) -> bool {
    let patterns = PATTERNS.lock().unwrap();
    (0..garments.len()).all(|k| patterns.contains_key(&key_of(build, &layers_to(garments, k))))
}

/// Makes the patterns for `garments` put on in order by someone of `t`'s build, if they aren't made already.
pub(crate) fn prepare(t: &Template, garments: &[Garment]) {
    for k in 0..garments.len() {
        pattern(t, &layers_to(garments, k));
    }
}

/// Some cloth by itself: its points and its triangles.
pub(crate) type Piece = (Vec<Vertex>, Vec<[u32; 3]>);

/// Each of `garments` as it's cut for `t`'s build, put on in order, for somebody seen from further off: `thinned` is given each
/// once, less what's turned under at its edges, which is only seen from close to.
pub(crate) fn worn(t: &Template, garments: &[Garment], thinned: impl Fn(&[Vertex], &[[u32; 3]]) -> Piece) -> Vec<&'static Piece> {
    (0..garments.len())
        .map(|k| {
            let made = pattern(t, &layers_to(garments, k));
            made.from_afar.get_or_init(|| thinned(&made.vertices, &[&made.triangles[..made.turned.start], &made.triangles[made.turned.end..]].concat()))
        })
        .collect()
}

/// How far inside the edges of what's worn over it a point of the standing body is, m: the skin's at `at` in `segment`, or
/// that of a garment of `layer`. Less than nothing if it's bare.
pub(crate) fn under(marks: &Landmarks, garments: &[Garment], layer: Option<u8>, segment: usize, at: Vec3) -> f32 {
    garments.iter().filter(|g| layer.is_none_or(|layer| g.cut.layer() > layer)).map(|g| g.cut.covers(marks, segment, at)).fold(f32::MIN, f32::max)
}

/// Which of `garments` each of some points of the skin is out of sight under, however they move, a bit for each: or of those worn
/// over the `own`th, for that one's points.
pub(crate) fn hidden_by(marks: &Landmarks, garments: &[Garment], own: Option<usize>, points: &[Vertex]) -> Arc<Vec<u8>> {
    /// Cloth under cloth goes with it, and needn't be seen so far in, m, unless what's over it swings: a waistband came through
    /// a shirt whenever anybody bent.
    const UNDER: f32 = 0.015;
    const RIDES: f32 = 0.1;
    let over = |&(k, g): &(usize, &Garment)| own.is_none_or(|own| k > own && g.cut.layer() > garments[own].cut.layer());
    let deep = |g: &Garment| match (own.map(|k| garments[k].cut), g.cut.hides(g.fit)) {
        (Some(Cut::Bra), None) if g.cut == Cut::Dress => Some(UNDER),
        (_, None) => None,
        (Some(_), _) if g.loose() => Some(RIDES),
        (Some(_), Some(within)) => Some(within.min(UNDER)),
        (None, within) => within,
    };
    let over: Vec<(u8, Cut, f32)> = garments.iter().enumerate().take(8).filter(over).filter_map(|(k, g)| Some((1 << k, g.cut, deep(g)?))).collect();
    if over.is_empty() {
        return Arc::default();
    }
    let hidden = |v: &Vertex| {
        let at = if own.is_some() { v.rest + v.off } else { v.rest };
        over.iter().filter(|(_, cut, within)| cut.covers(marks, v.segment as usize, at) > *within).fold(0, |all, o| all | o.0)
    };
    Arc::new(points.par_iter().with_min_len(1024).map(hidden).collect())
}

/// Which of those points are out of sight now, under something that hasn't been cut open near them.
pub(crate) fn unseen(covered: &[u8], points: &[Vertex], clothes: &[Drape]) -> Vec<bool> {
    let shut = |under: u8, v: &Vertex| under != 0 && clothes.iter().take(8).enumerate().any(|(k, worn)| under >> k & 1 == 1 && !worn.opened_at(v.rest));
    covered.par_iter().zip(points).with_min_len(2048).map(|(&under, v)| shut(under, v)).collect()
}

/// The smallest piece of cloth a garment has, m²: a hand's width square. Less is a scrap the cut left hanging off an
/// arm, a hem or a collar, which swings about by itself.
const LEAST_PIECE: f32 = 0.01;

/// Takes out of `triangles` every piece of them that's joined to nothing else and is smaller than `LEAST_PIECE`.
fn drop_scraps(vertices: &[Vertex], triangles: &mut Vec<[u32; 3]>) {
    let at = |i: u32| vertices[i as usize].rest + vertices[i as usize].off;
    let mut one: Vec<u32> = (0..vertices.len() as u32).collect();
    let root = |one: &mut Vec<u32>, mut i: u32| {
        while one[i as usize] != i {
            one[i as usize] = one[one[i as usize] as usize];
            i = one[i as usize];
        }
        i
    };
    for t in triangles.iter() {
        for k in 1..3 {
            let (a, b) = (root(&mut one, t[0]), root(&mut one, t[k]));
            one[a.max(b) as usize] = a.min(b);
        }
    }
    let mut area: HashMap<u32, f32> = HashMap::default();
    for t in triangles.iter() {
        *area.entry(root(&mut one, t[0])).or_default() += (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).length() / 2.0;
    }
    triangles.retain(|t| area[&root(&mut one, t[0])] >= LEAST_PIECE);
}

/// The point of cloth at `p` of somebody stood `stood`, on whatever skin's under it. What's cut round the legs together goes
/// by the thigh it's in front of, and a little by the pelvis: with all of it by the thighs, a hem came apart between
/// them, and with all of it by the pelvis a thigh came through it at every step. A skirt swings, so it's kept off
/// them and hangs from the pelvis alone.
fn put_on(t: &Template, m: &Landmarks, cut: Cut, skin: &Bounded, p: Vec3, stood: Stood) -> (Vertex, Mat4) {
    /// How far off the skin it takes to be bent by where it is itself, m, and not by the skin under it: an elbow comes through
    /// a sleeve that isn't bent with it, and round both legs, or under the arm, it's on neither.
    const CLOSE: (f32, f32) = (0.015, 0.035);
    let mut under = p;
    for _ in 0..4 {
        under += way_out(skin, under) * skin.depth(under);
    }
    let off = ((under.distance(p) - CLOSE.0) / (CLOSE.1 - CLOSE.0)).clamp(0.0, 1.0);
    let (mut vertex, back) = t.hang(under.lerp(p, off), stood.legs_out);
    if !stood.legs_out && p.y < m.hip {
        if matches!(cut, Cut::Skirt | Cut::Dress) {
            (vertex.segment, vertex.piece, vertex.blend) = (0, 0, Blend::default());
        } else {
            const PELVIS: f32 = 0.08;
            let share = PELVIS * ((m.hip - p.y) / 0.04).min(1.0);
            let own = vertex.piece;
            vertex.blend = Blend::of(own, vertex.blend.shares(own).map(|(piece, w)| (piece, w * (1.0 - share))).chain([(0, share)]));
        }
    }
    let under_at = back.transform_point3(under);
    vertex.rest = flesh::onto(&t.quick, under_at);
    vertex.off = back.transform_point3(p) - vertex.rest;
    (vertex, back)
}

/// Presses flat any point of cloth that stands out of the ones round it by more than half a `cell` of the grid it was cut on,
/// which is steeper than any fold: at the point of a shoulder, where what's cut round a lifted arm is let down with it, one that
/// went with the chest and its neighbour with the arm made a horn.
fn iron(cloth: &mut [Vertex], triangles: &[[u32; 3]], cell: f32) {
    let mut beside: Vec<Vec<u32>> = vec![Vec::new(); cloth.len()];
    for t in triangles {
        for k in 0..3 {
            beside[t[k] as usize].push(t[(k + 1) % 3]);
        }
    }
    let mut rim = vec![false; cloth.len()];
    for (a, on) in beside.iter().enumerate() {
        for &b in on.iter().filter(|&&b| !beside[b as usize].contains(&(a as u32))) {
            (rim[a], rim[b as usize]) = (true, true);
        }
    }
    for _ in 0..4 {
        let flat: Vec<Option<(Vec3, Vec3)>> = (0..cloth.len())
            .into_par_iter()
            .map(|i| {
                let round = beside[i].iter().map(|&k| &cloth[k as usize]);
                let count = beside[i].len() as f32;
                let middle = round.clone().map(|v| v.rest + v.off).sum::<Vec3>() / count;
                let off = middle - (cloth[i].rest + cloth[i].off);
                (!rim[i] && off.length_squared() > (0.5 * cell).powi(2)).then(|| (off, round.map(|v| v.normal).sum::<Vec3>().normalize_or(cloth[i].normal)))
            })
            .collect();
        for (v, flat) in cloth.iter_mut().zip(flat) {
            if let Some((off, normal)) = flat {
                v.off += off;
                v.normal = normal;
            }
        }
    }
}

/// Moves cloth out to lie `clear` of every point of `under`, m.
fn clear_of(cloth: &mut [Vertex], under: &Pattern, clear: f32) {
    /// How far to the side of a point one under it still holds it up, and how deep under one can be and be meant to be over it.
    const BESIDE: f32 = 0.016;
    const DEEP: f32 = 0.035;
    let key = |p: Vec3| (p / DEEP).floor().as_ivec3();
    // a sleeve hangs against the hip, and isn't over what's on it
    let arm = |v: &Vertex| matches!(v.segment, 7..=9 | 13..=15);
    let mut near: HashMap<glam::IVec3, Vec<(Vec3, bool)>> = HashMap::default();
    for v in under.vertices.iter() {
        near.entry(key(v.rest + v.off)).or_default().push((v.rest + v.off, arm(v)));
    }
    cloth.par_iter_mut().for_each(|v| {
        let at = v.rest + v.off;
        let mut out = 0.0_f32;
        for k in 0..27 {
            let beside = glam::IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
            for &(p, _) in near.get(&(key(at) + beside)).into_iter().flatten().filter(|p| p.1 == arm(v)) {
                let deep = (p - at).dot(v.normal);
                let aside = (p - at - v.normal * deep).length() / BESIDE;
                if aside < 1.0 && deep < DEEP {
                    out = out.max((deep + clear) * (1.0 - aside * aside * 0.5));
                }
            }
        }
        v.off += v.normal * out;
    });
}

impl Pattern {
    fn new(t: &Template, layers: &[Garment]) -> Pattern {
        let garment = layers.last().expect("a pattern is for a garment");
        let cut = garment.cut;
        let marks = Landmarks::of(t.build);
        let m = &marks;
        let shapes = layers_of(t, layers);
        let stood = cut.stood();
        // a strap, a sock, a shoe and an armhole are narrower than the grid
        let cell = match cut {
            Cut::Shoes | Cut::Trainers | Cut::Boots | Cut::Socks | Cut::Bra => 0.0075,
            Cut::Dress => CLOSE_CELL,
            _ if garment.loose() => CLOTH_CELL,
            _ => CLOSE_CELL,
        };
        let (mut low, mut high) = (t.bounds.0 - CLOTH_ROOM, t.bounds.1 + CLOTH_ROOM);
        // nobody's shoes are looked for up their back, nor a coat round their ankles, which on so fine a grid was most of what
        // an outfit took to cut. The legs are a little apart for some, so it goes on further than the edge
        high.y = high.y.min(0.08 + match cut {
            Cut::Shoes | Cut::Trainers => m.shoe_top,
            Cut::Boots | Cut::Socks => m.sock_top() + 0.03,
            Cut::Trousers | Cut::Jeans | Cut::Leggings | Cut::Hose | Cut::Skirt | Cut::Briefs | Cut::Boxers | Cut::Knickers => m.waist,
            _ => m.neck_top,
        });
        if stood.legs_out {
            (low.x, high.x) = (low.x.max(-0.45), high.x.min(0.45));
        } else {
            low.y = low.y.max(cut.hem(m) - 0.06);
        }
        let (points, triangles) = flesh::surface_nets(|p| laid(&shapes, m, p, stood, true), (low, high), cell);
        let skin = tailor::skin(t, stood);
        let mut vertices: Vec<Vertex> = points
            .par_iter()
            .map(|&p| {
                let (mut vertex, back) = put_on(t, m, cut, skin, p, stood);
                // it faces the way it would without its folds, which the shader puts back finer than the grid has them
                let ways = [Vec3::new(1.0, 1.0, 1.0), Vec3::new(1.0, -1.0, -1.0), Vec3::new(-1.0, 1.0, -1.0), Vec3::new(-1.0, -1.0, 1.0)];
                let out = -ways.into_iter().map(|way| way * laid(&shapes, m, p + way * 0.004, stood, false)).sum::<Vec3>();
                vertex.normal = back.transform_vector3(out).normalize_or(way_out(&t.quick, vertex.rest));
                vertex
            })
            .collect();

        // cut to its edges
        let mut inside: Vec<f32> = vertices.iter().map(|v| cut.covers(m, v.segment as usize, v.rest + v.off)).collect();
        // a point the edge passes close by is moved onto it rather than leaving a sliver between them: a sliver's
        // threads are a fraction of a millimeter, so the slack either side pulls it out into a spike
        let mut near = vec![false; vertices.len()];
        for tri in &triangles {
            for k in 0..3 {
                let (i, j) = (tri[k] as usize, tri[(k + 1) % 3] as usize);
                let (d, e) = (inside[i], inside[j]);
                if (d >= 0.0) != (e >= 0.0) && d != -1.0 && e != -1.0 {
                    let t = d / (d - e);
                    near[i] |= t < 0.25;
                    near[j] |= t > 0.75;
                }
            }
        }
        for (i, v) in vertices.iter_mut().enumerate() {
            if !near[i] {
                continue;
            }
            // down the slope of `covers` to where it's nought, through the standing body's frame
            let at = v.rest + v.off;
            let slope = Vec3::AXES.map(|axis| (cut.covers(m, v.segment as usize, at + axis * 1e-4) - inside[i]) / 1e-4);
            let slope = Vec3::from_array(slope);
            if slope.length_squared() > 1e-6 {
                v.off -= slope * (inside[i] / slope.length_squared());
            }
            inside[i] = 0.0;
        }
        let mut kept = Vec::new();
        // the point where the edge crosses each side of a triangle, made once for both triangles on that side
        let mut crossing: HashMap<(u32, u32), u32> = HashMap::default();
        for tri in triangles {
            let corners = tri.map(|i| inside[i as usize]);
            if corners.iter().all(|&d| d >= 0.0) {
                kept.push(tri);
                continue;
            }
            // -1 is nowhere near, not an edge
            if corners.iter().all(|&d| d < 0.0) || corners.contains(&-1.0) {
                continue;
            }
            let mut polygon = Vec::new();
            for k in 0..3 {
                let (d, e) = (corners[k], corners[(k + 1) % 3]);
                if d >= 0.0 {
                    polygon.push(tri[k]);
                }
                // a point on the edge is its own crossing
                if (d > 0.0 && e < 0.0) || (d < 0.0 && e > 0.0) {
                    let (i, j) = (tri[k], tri[(k + 1) % 3]);
                    let at = *crossing.entry((i.min(j), i.max(j))).or_insert_with(|| {
                        let (a, b, d, e) = if i < j { (i, j, d, e) } else { (j, i, e, d) };
                        vertices.push(vertices[a as usize].between(&vertices[b as usize], d / (d - e)));
                        vertices.len() as u32 - 1
                    });
                    polygon.push(at);
                }
            }
            kept.extend((1..polygon.len().saturating_sub(1)).map(|k| [polygon[0], polygon[k], polygon[k + 1]]));
        }
        // where the surface passes close to a corner of the grid it's cut from, it leaves sides a fraction of a
        // millimeter long, which pull out into spikes the same way: their ends are made one
        let mut one: Vec<u32> = (0..vertices.len() as u32).collect();
        let root = |one: &mut Vec<u32>, mut i: u32| {
            while one[i as usize] != i {
                one[i as usize] = one[one[i as usize] as usize];
                i = one[i as usize];
            }
            i
        };
        let at = |i: u32| vertices[i as usize].rest + vertices[i as usize].off;
        for tri in &kept {
            for k in 0..3 {
                let (i, j) = (tri[k], tri[(k + 1) % 3]);
                if at(i).distance(at(j)) < CLOTH_CELL * 0.15 {
                    let (a, b) = (root(&mut one, i), root(&mut one, j));
                    one[a.max(b) as usize] = a.min(b);
                }
            }
        }
        for i in kept.iter_mut().flatten() {
            *i = root(&mut one, *i);
        }
        kept.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
        drop_scraps(&vertices, &mut kept);
        let mut place = vec![u32::MAX; vertices.len()];
        let mut used: Vec<Vertex> = Vec::new();
        for i in kept.iter_mut().flatten() {
            if place[*i as usize] == u32::MAX {
                place[*i as usize] = used.len() as u32;
                used.push(vertices[*i as usize]);
            }
            *i = place[*i as usize];
        }
        iron(&mut used, &kept, cell);
        let least = if !garment.loose() { 0.0035 } else { 0.006 };
        for v in &mut used {
            let skin = way_out(&t.quick, v.rest);
            let underarm = v.rest.y > 1.24 && v.rest.y < 1.43 && (0.13..0.24).contains(&v.rest.x.abs());
            // where the arm meets the chest the skin's way out can be the other surface's
            let outward = if skin.dot(v.normal) > 0.5 { skin } else { v.normal };
            v.off += outward * (if underarm { 0.01 } else { least } - v.off.dot(outward)).max(0.0);
        }
        // what it lies over is where it was cut to be with everything out and let down, which isn't quite where the shapes have it
        for k in 0..layers.len() - 1 {
            clear_of(&mut used, pattern(t, &layers_to(layers, k)), (layers[k].fabric.thickness + garment.fabric.thickness) * 0.5 + if garment.loose() { 0.003 } else { 0.001 });
        }
        iron(&mut used, &kept, cell);
        let turned = tailor::finish(t, m, garment, &mut used, &mut kept);
        Pattern { stains: Arc::new(VertexBins::of(&used)), vertices: Arc::new(used), triangles: Arc::new(kept), turned, from_afar: OnceLock::new() }
    }
}

/// A garment on someone.
pub(crate) struct Drape {
    template: Arc<Template>,
    pub(crate) garment: Garment,
    pub(crate) vertices: Arc<Vec<Vertex>>,
    pub(crate) triangles: Arc<Vec<[u32; 3]>>,
    /// Drawn by itself in the world if it's loose; a tight one is drawn with the skin.
    pub(crate) object: Option<ObjectId>,
    hangs: Arc<Hangs>,
    /// Goes up whenever its points or threads aren't what they were, so what was worked out beside the game for those isn't put on these.
    pub(crate) changes: u32,
    pub(crate) stains: Arc<VertexBins>,
    /// Drawn hanging still from their bones, being too far off to see it move.
    pub(crate) still: bool,
    /// Blood's landed on it since, which shows once it's hung again.
    pub(crate) stained: bool,
    /// What it was cut over, ending with itself.
    stack: Vec<Garment>,
    /// How far each point of it can swing out before it meets what's worn over it.
    room: Arc<Vec<f32>>,
    /// Boxes round where it's been cut open.
    openings: Vec<(Vec3, Vec3)>,
    /// What each point it was cut with is out of sight under (see `hidden_by`).
    pub(crate) covered: Arc<Vec<u8>>,
}

/// Where every point of it is and was, and the threads between them with their lengths.
#[derive(Clone, Default)]
pub(crate) struct Hangs {
    /// The points its triangles use, which are all that's hung: cuts leave thousands in the wound that nothing uses
    /// any more. What's below goes by where a point is in this, which `place` has for each of them.
    points: Vec<u32>,
    place: Vec<u32>,
    at: Vec<Vec3>,
    was: Vec<Vec3>,
    threads: Vec<(u32, u32, f32)>,
    slack: Vec<f32>,
    /// The bones it last hung from, and how many steps running nothing in it has moved to speak of.
    bones: Vec<Mat4>,
    quiet: u32,
    /// What's still joined (see `Joined`) and the triangles drawn, which only change when the person's pieces come
    /// apart or the threads are tied again: `joined_for` is the groups they were worked out for.
    joined: Vec<Joined>,
    shown: Vec<[u32; 3]>,
    joined_for: Option<Vec<usize>>,
}

/// The points on one group of the person's pieces that are still joined, and its threads and drawn triangles, which
/// go by where a point is in that list. Groups apart share no point, so each is worked on by a core of its own.
#[derive(Clone, Default)]
struct Joined {
    points: Vec<u32>,
    threads: Vec<(u32, u32, f32)>,
    shown: Vec<[u32; 3]>,
}

/// The points and threads of a garment, worked out again after something's been through it.
#[derive(Default)]
pub(crate) struct Tied {
    /// Which of the points it hung by before it still has.
    still: Vec<bool>,
    points: Vec<u32>,
    place: Vec<u32>,
    threads: Vec<(u32, u32, f32)>,
    slack: Vec<f32>,
    joined: Vec<Joined>,
    shown: Vec<[u32; 3]>,
    joined_for: Option<Vec<usize>>,
}

impl Drape {
    #[cfg(test)]
    pub(crate) fn new(template: Arc<Template>, garment: Garment, object: Option<ObjectId>) -> Drape {
        Drape::over(template, garment, &[], object)
    }

    /// `garment` put on over `under`, the layers already on in the order they went on: it's cut round them.
    pub(crate) fn over(template: Arc<Template>, garment: Garment, under: &[Garment], object: Option<ObjectId>) -> Drape {
        let all: Vec<Garment> = under.iter().copied().chain([garment]).collect();
        let layers = layers_to(&all, under.len());
        let pattern = pattern(&template, &layers);
        Drape { template, garment, vertices: pattern.vertices.clone(), triangles: pattern.triangles.clone(), object, hangs: Arc::default(), changes: 0, stains: pattern.stains.clone(), still: false, stained: false, stack: layers, room: Default::default(), openings: Vec::new(), covered: Arc::default() }
    }

    /// Tells each garment of `worn`, put on in order, how far it can swing out before it meets what's over it.
    pub(crate) fn layer(worn: &mut [Drape]) {
        let Some(template) = worn.first().map(|w| w.template.clone()) else { return };
        let marks = Landmarks::of(template.build);
        let stacks: Vec<Vec<Layer>> = worn.iter().map(|w| layers_of(&template, &w.stack)).collect();
        for k in 0..worn.len() {
            let own = worn[k].garment;
            let overs: Vec<&Vec<Layer>> = stacks[k + 1..].iter().filter(|over| over.last().is_some_and(|(g, _)| g.cut.layer() > own.cut.layer())).collect();
            if overs.is_empty() {
                continue;
            }
            let room = worn[k]
                .vertices
                .iter()
                .map(|v| {
                    let at = v.rest + v.off;
                    // the sleeve that hangs beside somebody's hip isn't what's worn over it
                    let stood = Stood { arms_out: !matches!(v.segment, 7..=9 | 13..=15), legs_out: false };
                    let mut room = NO_LIMIT;
                    for over in &overs {
                        let (top, _) = over[over.len() - 1];
                        let within = top.cut.covers(&marks, v.segment as usize, at);
                        if within > -LAYER_EDGE {
                            let clear = (own.fabric.thickness + top.fabric.thickness) * 0.5;
                            let free = (laid(over, &marks, at, stood, true) - clear).max(0.0);
                            room = room.min(NO_LIMIT + (free - NO_LIMIT) * felt(within, LAYER_EDGE));
                        }
                    }
                    room
                })
                .collect();
            worn[k].room = Arc::new(room);
        }
    }

    /// Something's been through it.
    pub(crate) fn open(&mut self, carve: &Carve) {
        let (triangles, vertices) = (self.triangles.len(), self.vertices.len());
        Flesh::open_skin(&mut self.vertices, &mut self.triangles, &mut self.stains, carve, true);
        // what's drawn is worked out again whatever happened: taking none away, it can still put them in another order
        self.changes += 1;
        Arc::make_mut(&mut self.hangs).joined_for = None;
        if self.triangles.len() != triangles || self.vertices.len() != vertices {
            self.retie();
            // the cloth round a hole gapes and flaps, and one big enough to climb into has no use for being told where
            const ROUND: f32 = 0.1;
            const MOST: usize = 24;
            let hole = (carve.low - ROUND, carve.high + ROUND);
            let full = self.openings.len() >= MOST;
            match self.openings.last_mut() {
                Some(last) if full => *last = (last.0.min(hole.0), last.1.max(hole.1)),
                _ => self.openings.push(hole),
            }
        }
    }

    /// Whether it's been cut open near a point of the standing body.
    pub(crate) fn opened_at(&self, p: Vec3) -> bool {
        self.openings.iter().any(|(low, high)| p.cmpge(*low).all() && p.cmple(*high).all())
    }

    /// Its threads have to be worked out again: some are gone, or there are more of them.
    pub(crate) fn retie(&mut self) {
        self.changes += 1;
        Arc::make_mut(&mut self.hangs).threads.clear();
    }

    /// The same garment for somebody to open while this one goes on being worn.
    pub(crate) fn beside(&self) -> Drape {
        Drape {
            template: self.template.clone(),
            garment: self.garment,
            vertices: self.vertices.clone(),
            triangles: self.triangles.clone(),
            object: self.object,
            hangs: Arc::new(Hangs { points: self.hangs.points.clone(), ..Hangs::default() }),
            changes: self.changes,
            stains: self.stains.clone(),
            still: self.still,
            stained: self.stained,
            stack: self.stack.clone(),
            room: self.room.clone(),
            openings: self.openings.clone(),
            covered: self.covered.clone(),
        }
    }

    /// The same garment as it is, to be worked out beside the game while this one's worn (see `Context::swing`).
    pub(crate) fn as_it_is(&self) -> Drape {
        Drape { hangs: self.hangs.clone(), ..self.beside() }
    }

    /// Steps it and gives what to draw as `step` does, with every point hung from the bones it goes with, so that what's drawn can go
    /// on with them until the next step's been worked out (see `carried`), and how it hangs then.
    pub(crate) fn swung(mut self, bones: &[Mat4], group: &[usize], scale: f32, gravity: Vec3, dt: f32) -> (MeshData, Arc<Hangs>) {
        let mut mesh = self.step(bones, group, scale, gravity, dt);
        for (v, &i) in mesh.vertices.iter_mut().zip(&self.hangs.points) {
            let on = &self.vertices[i as usize];
            let there = |other: u32| group.get(other as usize).is_some_and(|g| group.get(on.piece as usize) == Some(g)) && bones.get(other as usize).is_some_and(|m| *m != Mat4::ZERO);
            (v.bones, v.weights) = on.blend.only(there).bones(on.piece);
        }
        (mesh, self.hangs)
    }

    /// Goes on from where that left it.
    pub(crate) fn go_on_from(&mut self, hangs: Arc<Hangs>) {
        (self.hangs, self.still) = (hangs, false);
    }

    /// Whether there's nothing drawn of it yet.
    pub(crate) fn is_new(&self) -> bool {
        !self.still && self.hangs.bones.is_empty()
    }

    /// How far each bone has gone since it was last worked out, for what was drawn of it then to go with them.
    pub(crate) fn carried(&self, bones: &[Mat4]) -> Vec<Mat4> {
        let then = self.hangs.bones.iter().copied().chain(std::iter::repeat(Mat4::ZERO));
        bones.iter().zip(then).map(|(now, then)| if *now == Mat4::ZERO || then == Mat4::ZERO { Mat4::IDENTITY } else { *now * then.inverse() }).collect()
    }

    /// How it hangs once it's been opened, for someone whose pieces are in these groups. Only one that swings needs it.
    pub(crate) fn tied(&self, group: &[usize], scale: f32) -> Option<Tied> {
        if self.object.is_none() || self.still || self.hangs.points.is_empty() {
            return None;
        }
        let mut tied = self.threads(scale);
        (tied.joined, tied.shown) = self.sorted(&tied.points, &tied.place, &tied.threads, group);
        tied.joined_for = Some(group.to_vec());
        Some(tied)
    }

    /// Goes on as `opened`, which `beside` made from it.
    pub(crate) fn go_on_as(&mut self, opened: Drape, tied: Option<Tied>) {
        self.changes += 1;
        Arc::make_mut(&mut self.hangs).joined_for = None;
        if !Arc::ptr_eq(&self.triangles, &opened.triangles) || self.vertices.len() != opened.vertices.len() {
            match tied.filter(|tied| tied.still.len() == self.hangs.points.len()) {
                Some(tied) => self.hang_by(tied),
                None => self.retie(),
            }
        }
        (self.vertices, self.triangles, self.stains, self.openings) = (opened.vertices, opened.triangles, opened.stains, opened.openings);
    }

    fn tie(&mut self, scale: f32) {
        let tied = self.threads(scale);
        self.hang_by(tied);
    }

    fn hang_by(&mut self, tied: Tied) {
        let hangs = Arc::make_mut(&mut self.hangs);
        for list in [&mut hangs.at, &mut hangs.was] {
            let mut k = 0;
            list.retain(|_| {
                k += 1;
                tied.still[k - 1]
            });
        }
        (hangs.points, hangs.place, hangs.threads, hangs.slack) = (tied.points, tied.place, tied.threads, tied.slack);
        (hangs.joined, hangs.shown, hangs.joined_for) = (tied.joined, tied.shown, tied.joined_for);
    }

    fn threads(&self, scale: f32) -> Tied {
        let mut used = vec![false; self.vertices.len()];
        for &i in self.triangles.iter().flatten() {
            used[i as usize] = true;
        }
        // those hung already go on from where they've got to. They come first: a point's only ever added at the end,
        // and one that's left out stays out
        let still: Vec<bool> = self.hangs.points.iter().map(|&i| used[i as usize]).collect();
        let points: Vec<u32> = (0..self.vertices.len() as u32).filter(|&i| used[i as usize]).collect();
        let mut place = vec![u32::MAX; self.vertices.len()];
        for (k, &i) in points.iter().enumerate() {
            place[i as usize] = k as u32;
        }
        let mut threads = Vec::with_capacity(self.triangles.len() * 3 / 2);
        // each point's threads to points numbered after it, which are few: a set of all the edges hashed one by one
        // took twice as long (measured), and a cut garment has a hundred thousand
        let mut seen = vec![Vec::new(); self.vertices.len()];
        let at = |i: u32| self.vertices[i as usize].rest + self.vertices[i as usize].off;
        for t in self.triangles.iter() {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let ends: &mut Vec<u32> = &mut seen[a.min(b) as usize];
                if !ends.contains(&a.max(b)) {
                    ends.push(a.max(b));
                    threads.push((place[a as usize], place[b as usize], at(a).distance(at(b)) * scale));
                }
            }
        }
        // cut cloth hangs open, with nothing to hold it to where it was
        let (cut, marks) = (self.garment.cut, Landmarks::of(self.template.build));
        let slack = points
            .iter()
            .map(|&i| {
                let v = &self.vertices[i as usize];
                let slack = cut.slack(&marks, v.segment as usize, v.rest + v.off) + if v.bruise > 0.1 { 0.025 * v.bruise } else { 0.0 };
                // it can't swing out further than the room there is to what's worn over it
                slack.min(self.room.get(i as usize).copied().unwrap_or(NO_LIMIT)) * scale
            })
            .collect();
        Tied { still, points, place, threads, slack, ..Tied::default() }
    }

    /// What's still joined of it for someone whose pieces are in these groups, and the triangles drawn.
    fn sorted(&self, points: &[u32], place: &[u32], threads: &[(u32, u32, f32)], group: &[usize]) -> (Vec<Joined>, Vec<[u32; 3]>) {
        // the group each point's piece is in, looked up once: the threads and the triangles want it for each point
        // they join, and reading it off the points themselves, a cache line apiece, was most of their time
        let on: Vec<Option<usize>> = points.iter().map(|&i| group.get(self.vertices[i as usize].piece as usize).copied()).collect();
        let (mut groups, mut joined): (Vec<Option<usize>>, Vec<Joined>) = Default::default();
        let (mut of, mut local) = (vec![0; on.len()], vec![0; on.len()]);
        for (k, g) in on.iter().enumerate() {
            let set = groups.iter().position(|other| other == g).unwrap_or_else(|| {
                groups.push(*g);
                joined.push(Joined::default());
                joined.len() - 1
            });
            (of[k], local[k]) = (set, joined[set].points.len() as u32);
            joined[set].points.push(k as u32);
        }
        // the threads between pieces that have come apart hold nothing
        for &(a, b, length) in threads {
            let (a, b) = (a as usize, b as usize);
            if on[a] == on[b] {
                joined[of[a]].threads.push((local[a], local[b], length));
            }
        }
        // its triangles, less those between pieces that aren't in the same group any more, which have torn
        let mut shown = Vec::with_capacity(self.triangles.len());
        for t in self.triangles.iter() {
            let k = t.map(|i| place[i as usize] as usize);
            let on = k.map(|k| on[k]);
            if on[0].is_some_and(|g| g != usize::MAX) && on[0] == on[1] && on[1] == on[2] {
                shown.push(k.map(|k| k as u32));
                joined[of[k[0]]].shown.push(k.map(|k| local[k]));
            }
        }
        (joined, shown)
    }

    /// What to draw of it far off: skinned to the person's bones, so it only has to be made again when it's changed.
    pub(crate) fn hang_still(&mut self, group: &[usize]) -> MeshData {
        (self.still, self.stained) = (true, false);
        self.changes += 1;
        self.hangs = Arc::default();
        let mut mesh = MeshData::default();
        for v in self.vertices.iter() {
            let (bones, weights) = v.blend.only(|other| group.get(other as usize).is_some_and(|&g| g != usize::MAX && group.get(v.piece as usize) == Some(&g))).bones(v.piece);
            mesh.add_skinned_vertex(v.rest + v.off, v.rest + v.off, v.faces(v.normal), self.material(v), bones, weights);
        }
        mesh.indices = self.whole(group).into_iter().flatten().collect();
        mesh
    }

    /// Its triangles, less those between pieces that aren't in the same `group` any more, which have torn.
    fn whole(&self, group: &[usize]) -> Vec<[u32; 3]> {
        let held = |t: &&[u32; 3]| {
            let on = t.map(|i| group.get(self.vertices[i as usize].piece as usize));
            on[0].is_some_and(|&g| g != usize::MAX) && on[0] == on[1] && on[1] == on[2]
        };
        self.triangles.iter().filter(held).copied().collect()
    }

    /// Hangs it from `bones` for `dt` and gives what to draw, where it is in the world.
    /// Whether it has come to rest on someone who hasn't moved since: it can be left as it was last drawn.
    pub(crate) fn rests(&self, bones: &[Mat4]) -> bool {
        self.hangs.quiet >= 20 && self.hangs.bones.len() == bones.len() && self.hangs.bones.iter().zip(bones).all(|(a, b)| a.abs_diff_eq(*b, 1e-5))
    }

    pub(crate) fn step(&mut self, bones: &[Mat4], group: &[usize], scale: f32, gravity: Vec3, dt: f32) -> MeshData {
        self.still = false;
        let torso = [
            (0, Vec3::new(0.0, 0.946, -0.012), Vec3::new(0.0, 0.994, -0.012), Vec3::new(0.151, 0.076, 0.099)),
            (1, Vec3::new(0.0, 1.145, -0.005), Vec3::new(0.0, 1.225, -0.005), Vec3::new(0.127, 0.084, 0.089)),
            (2, Vec3::new(0.0, 1.33, -0.007), Vec3::new(0.0, 1.39, -0.007), Vec3::new(0.164, 0.083, 0.103)),
        ];
        let limbs = [(4, 1.0), (10, -1.0)].into_iter().flat_map(|(first, side)| [
            (first, Vec3::new(side * 0.09, 0.57, 0.0), Vec3::new(side * 0.09, 0.86, 0.0), Vec3::new(0.074, 0.079, 0.075)),
            (first + 3, Vec3::new(side * 0.2, 1.18, 0.0), Vec3::new(side * 0.19, 1.39, 0.0), Vec3::splat(0.044)),
            (first + 4, Vec3::new(side * 0.2, 0.91, 0.0), Vec3::new(side * 0.2, 1.11, 0.0), Vec3::splat(0.034)),
        ]);
        // an arm hangs against the hip, over the cloth of a skirt or dress that it doesn't have a sleeve for, and pushing
        // that out of the arm made flaps and spikes along it
        let under_arms = matches!(self.garment.cut, Cut::Skirt | Cut::Dress);
        let solids: Vec<_> = torso.into_iter().chain(limbs).filter_map(|(segment, a, b, radii)| {
            if under_arms && matches!(segment, 7 | 8 | 13 | 14) {
                return None;
            }
            let bone = *bones.get(segment)?;
            if bone == Mat4::ZERO || group.get(segment) == Some(&usize::MAX) {
                return None;
            }
            // Stretch a capsule across the width and depth of the torso.
            let inward = bone.inverse();
            let from = Mat4::from_scale((radii + 0.003).recip()) * Mat4::from_translation(-a) * inward;
            let axis = (b - a) / (radii + 0.003);
            // and a ball round it in the world, so a point nowhere near it is passed over at a glance: a piece is
            // turned and scaled the same every way, and a hundredth and a millimeter over keep rounding from ever
            // leaving out a point that's in it
            let reach = (b - a).length() * 0.5 + (radii + 0.003).max_element();
            let scaled = bone.x_axis.truncate().length().max(bone.y_axis.truncate().length()).max(bone.z_axis.truncate().length());
            let near = (reach * scaled * 1.01 + 0.001).powi(2);
            Some((segment, bone, inward, from, axis, axis / axis.length_squared(), bone.transform_point3((a + b) * 0.5), near))
        }).collect();
        // which way is up them where each piece of them is, for what can't ride far up it: a leg's is the hips'
        let up_from = |segment: usize| bones.get(segment).map(|bone| bone.y_axis.truncate().normalize_or_zero()).unwrap_or_default();
        let ups = [up_from(0), up_from(1), up_from(2)];
        let rides = !matches!(self.garment.cut, Cut::Skirt | Cut::Dress);
        let template = self.template.clone();
        let t = &template;
        let clear = |mut at: Vec3| {
            for &(segment, bone, inward, from, axis, along, middle, near) in &solids {
                if at.distance_squared(middle) >= near {
                    continue;
                }
                let p = from.transform_point3(at);
                let center = axis * p.dot(along).clamp(0.0, 1.0);
                let off = p - center;
                if off.length_squared() < 1.0 {
                    let rest = inward.transform_point3(at);
                    if t.depth_in(segment, rest) >= -0.012 {
                        let Some((depth, out)) = t.depths.at(rest) else { continue };
                        if depth > -0.003 {
                            at += bone.transform_vector3(out * (depth + 0.003));
                        }
                    }
                }
            }
            at
        };
        // keeping cloth out of the body is most of the work and each point's is its own, so they share the cores. In
        // short runs: the points a cut adds are all together at the end, and all in the wound, where it costs most
        const RUN: usize = 256;
        if self.hangs.threads.is_empty() {
            self.tie(scale);
        }
        if self.hangs.joined_for.as_deref() != Some(group) {
            let sorted = self.sorted(&self.hangs.points, &self.hangs.place, &self.hangs.threads, group);
            let hangs = Arc::make_mut(&mut self.hangs);
            ((hangs.joined, hangs.shown), hangs.joined_for) = (sorted, Some(group.to_vec()));
        }
        let vertices = &self.vertices;
        let hangs = Arc::make_mut(&mut self.hangs);
        let sits: Vec<(Vec3, Vec3)> = hangs
            .points
            .par_iter()
            .with_max_len(RUN)
            .map(|&i| {
                let v = &vertices[i as usize];
                let there = |other: u32| group.get(other as usize).is_some_and(|g| group.get(v.piece as usize) == Some(g)) && bones.get(other as usize).is_some_and(|m| *m != Mat4::ZERO);
                let (hung, weights) = v.blend.only(there).bones(v.piece);
                let (mut at, mut out) = (Vec3::ZERO, Vec3::ZERO);
                for (bone, w) in hung.into_iter().zip([1.0 - weights[0] - weights[1], weights[0], weights[1]]) {
                    at += bones[bone as usize].transform_point3(v.rest + v.off) * w;
                    out += bones[bone as usize].transform_vector3(v.normal) * w;
                }
                (clear(at), out.normalize_or(Vec3::Y))
            })
            .collect();
        // over another layer, the cloth between them (about 3 mm for the thinnest) is all it has to be pressed in by: past
        // 1 mm the layer under shows through it
        let pressed_in = if self.stack.len() > 1 { 0.001 * scale } else { f32::MAX };
        for (k, &(to, _)) in sits.iter().enumerate().skip(hangs.at.len()) {
            debug_assert_eq!(k, hangs.at.len());
            hangs.at.push(to);
            hangs.was.push(to);
        }
        if dt > 0.0 {
            let dt = dt.min(1.0 / 30.0);
            // air and the rub of it on skin slow it
            let keeps = (-7.0 * dt).exp();
            for ((at, was), &(to, _)) in hangs.at.iter_mut().zip(&mut hangs.was).zip(&sits) {
                let moved = (*at - *was) * keeps + gravity * dt * dt;
                *was = *at;
                *at += moved;
                // stood up somewhere else altogether
                let distance = at.distance_squared(to);
                if !distance.is_finite() || distance > 0.16 {
                    (*at, *was) = (to, to);
                }
            }
            for _ in 0..2 {
                // a group's threads one after another, each pulling on where the last left its points, and the groups
                // all at once
                let pulled: Vec<Vec<Vec3>> = hangs
                    .joined
                    .par_iter()
                    .map(|set| {
                        if set.threads.is_empty() {
                            return Vec::new();
                        }
                        let mut at: Vec<Vec3> = set.points.iter().map(|&k| hangs.at[k as usize]).collect();
                        for &(a, b, length) in &set.threads {
                            let (a, b) = (a as usize, b as usize);
                            let way = at[b] - at[a];
                            let far = way.length();
                            let give = if far > length { 0.5 } else { 0.5 * SQUASHED };
                            let pull = way * ((far - length) / far.max(1e-5) * give);
                            at[a] += pull;
                            at[b] -= pull;
                        }
                        at
                    })
                    .collect();
                for (set, at) in hangs.joined.iter().zip(pulled) {
                    for (&k, p) in set.points.iter().zip(at) {
                        hangs.at[k as usize] = p;
                    }
                }
                hangs.at.par_iter_mut().zip(&sits).zip(&hangs.slack).zip(&hangs.points).with_max_len(RUN).for_each(|(((at, &(to, normal)), slack), &i)| {
                    let off = *at - to;
                    // no further in than a bit of the room there was, or whatever is worn under it shows
                    let deep = (vertices[i as usize].off.length() * scale * 0.25).min(*slack).min(pressed_in);
                    let out = off.dot(normal);
                    let off = if out < -deep { off - normal * (out + deep) } else { off };
                    let off = off.clamp_length_max(*slack);
                    let up = match vertices[i as usize].segment {
                        segment @ 0..=2 if rides => ups[segment as usize],
                        4 | 10 if rides => ups[0],
                        _ => Vec3::ZERO,
                    };
                    *at = clear(to + off - up * (off.dot(up) - RIDES_UP * scale).max(0.0));
                });
            }
            // a third of a millimeter in a step is as good as still
            let moved = hangs.at.iter().zip(&hangs.was).map(|(at, was)| at.distance_squared(*was)).fold(0.0, f32::max);
            hangs.quiet = if moved < 0.0003 * 0.0003 { hangs.quiet + 1 } else { 0 };
        }
        hangs.bones.clear();
        hangs.bones.extend_from_slice(bones);
        let drag = (-85.0 * dt.min(1.0 / 30.0)).exp();
        hangs.at.par_iter_mut().zip(&mut hangs.was).with_max_len(RUN).for_each(|(at, was)| {
            let clear = clear(*at);
            if let Some(out) = (clear - *at).try_normalize() {
                let slide = (*at - *was).reject_from(out) * 0.25;
                *at = clear;
                *was = clear - slide;
            } else if dt > 0.0 {
                *was = at.lerp(*was, drag);
            }
        });
        let hangs = &self.hangs;
        // a point's triangles are all in its group, so each group's are added up by itself, in the order they come
        let summed: Vec<Vec<Vec3>> = hangs
            .joined
            .par_iter()
            .map(|set| {
                let mut normals = vec![Vec3::ZERO; set.points.len()];
                for t in &set.shown {
                    let [a, b, c] = t.map(|k| hangs.at[set.points[k as usize] as usize]);
                    let normal = (b - a).cross(c - a);
                    for &k in t {
                        normals[k as usize] += normal;
                    }
                }
                normals
            })
            .collect();
        let mut normals = vec![Vec3::ZERO; hangs.points.len()];
        for (set, summed) in hangs.joined.iter().zip(summed) {
            for (&k, normal) in set.points.iter().zip(summed) {
                normals[k as usize] = normal;
            }
        }
        // drawn where it is, hung from the one bone it's given, which is none at all
        let drawn = hangs
            .points
            .par_iter()
            .zip(&hangs.at)
            .zip(normals)
            .with_max_len(RUN)
            .map(|((&i, &at), normal)| {
                let v = &self.vertices[i as usize];
                glengine_render::Vertex::skinned(at, v.rest + v.off, v.faces(normal.normalize_or(Vec3::Y)), self.material(v), [0; 3], [0.0; 2])
            })
            .collect();
        MeshData { vertices: drawn, indices: hangs.shown.iter().flatten().copied().collect() }
    }

    pub(crate) fn material(&self, v: &Vertex) -> Material {
        // the shader takes its metalness for how much blood's in it
        // burnt cloth goes to char before the skin under it does
        let char = (v.burn * 1.6).min(1.0);
        Material::new(self.garment.fabric.color.lerp(Vec3::splat(0.03), char), 0.9 + v.dry, v.blood, self.garment.cut.surface())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::Sex;

    fn surface_over(layers: &[Layer], m: &Landmarks, p: Vec3) -> f32 {
        laid(layers, m, p, Stood { arms_out: false, legs_out: false }, true)
    }

    const ALL: [Cut; 5] = [Cut::Shirt, Cut::Trousers, Cut::Jack, Cut::Hose, Cut::Shoes];

    fn worn(cut: Cut) -> &'static Pattern {
        let fit = match cut {
            Cut::Shirt => Fit::Fitted,
            Cut::Jack => Fit::Loose,
            _ => Fit::Close,
        };
        pattern(&flesh::man(), &[Garment::new(cut, Vec3::splat(0.5), fit)])
    }

    #[test]
    fn every_garment_stands_off_the_skin() {
        let template = flesh::man();
        let anatomy = &template.insides.anatomy;
        for cut in ALL {
            let pattern = worn(cut);
            assert!(pattern.triangles.len() > 800, "{cut:?} is {} triangles", pattern.triangles.len());
            let under = pattern.vertices.iter().filter(|v| v.off.length() < 0.0015).count();
            assert!(under * 40 < pattern.vertices.len(), "{under} of {} points of the {cut:?} are on the skin", pattern.vertices.len());
            let off = pattern.vertices.iter().filter(|v| anatomy.depth(v.rest).abs() > 0.01).count();
            assert!(off * 12 < pattern.vertices.len(), "{off} points of the {cut:?} have no skin under them");
        }
    }

    #[test]
    fn a_shirt_hangs_without_falling_off() {
        let mut shirt = Drape::new(flesh::man(), crate::cloth::SHIRT, None);
        let bones = vec![Mat4::IDENTITY; 16];
        let group = vec![0; 16];
        for _ in 0..120 {
            shirt.step(&bones, &group, 1.0, Vec3::NEG_Y * 9.81, 1.0 / 60.0);
        }
        let furthest = shirt.vertices.iter().zip(&shirt.hangs.at).map(|(v, at)| at.distance(v.rest + v.off)).fold(0.0, f32::max);
        assert!((0.002..0.07).contains(&furthest), "it's moved {furthest} m");
        let moving = shirt.hangs.at.iter().zip(&shirt.hangs.was).map(|(a, b)| a.distance(*b) * 60.0).fold(0.0, f32::max);
        assert!(moving < 0.25, "it never settles: {moving} m/s");
    }

    /// Hung by the feet, the tails of a shirt go no further up them than a hand's thickness, and still swing out.
    #[test]
    fn a_shirt_doesnt_ride_up() {
        for garment in [crate::cloth::SHIRT, Garment::new(Cut::TShirt, Vec3::ONE, Fit::Loose)] {
            let mut shirt = Drape::new(flesh::man(), garment, None);
            let (bones, group) = (vec![Mat4::IDENTITY; 16], vec![0; 16]);
            let highest = |shirt: &Drape| {
                let trunk = shirt.hangs.points.iter().zip(&shirt.hangs.at).map(|(&i, at)| (&shirt.vertices[i as usize], at)).filter(|(v, _)| matches!(v.segment, 0..=2 | 4 | 10));
                trunk.map(|(v, at)| at.y - (v.rest + v.off).y).fold(0.0, f32::max)
            };
            for (way, seconds) in [(Vec3::Y, 2.0), (Vec3::new(0.0, 0.7, 0.7), 1.0)] {
                for _ in 0..(seconds * 60.0) as usize {
                    shirt.step(&bones, &group, 1.0, way * 9.81, 1.0 / 60.0);
                }
                assert!(highest(&shirt) < 0.03, "{} rides {} m up", garment.cut.name(), highest(&shirt));
            }
            let out = shirt.hangs.points.iter().zip(&shirt.hangs.at).map(|(&i, at)| at.distance(shirt.vertices[i as usize].rest + shirt.vertices[i as usize].off)).fold(0.0, f32::max);
            assert!(out > 0.015, "it hardly moves: {out} m");
        }
    }

    #[test]
    fn step_does_not_stretch_cloth_across_severed_groups_or_toward_zero() {
        let mut shirt = Drape::new(flesh::man(), crate::cloth::SHIRT, None);
        let blend_idx = shirt.vertices.iter().position(|v| v.blend.with().count() == 1).unwrap();
        let (piece, other) = (shirt.vertices[blend_idx].piece as usize, shirt.vertices[blend_idx].blend.with().next().unwrap().0 as usize);
        let mut bones = vec![Mat4::IDENTITY; 16];
        bones[other] = Mat4::ZERO;
        let mut group = vec![0; 16];
        group[other] = 1;

        let still = shirt.hang_still(&group);
        let expected = shirt.vertices[blend_idx].rest + shirt.vertices[blend_idx].off;
        let still_v = still.vertices.iter().find(|v| Vec3::from(v.position).distance(expected) < 1e-4).unwrap();
        assert_eq!(still_v.bones, [piece as u32; 3]);
        assert_eq!(still_v.weights, [0.0; 2]);

        for _ in 0..30 {
            shirt.step(&bones, &group, 1.0, Vec3::NEG_Y * 9.81, 1.0 / 60.0);
        }
        assert!(shirt.hangs.at[blend_idx].distance(expected) < 0.1, "blended vertex stretched to {}", shirt.hangs.at[blend_idx]);
        assert!(
            shirt.hangs.at.iter().zip(shirt.vertices.iter()).filter(|(_, v)| v.piece as usize != other).all(|(p, _)| p.y > 0.5),
            "cloth stretched toward origin"
        );
    }

    fn cut_in(cut: Cut, fit: Fit) -> &'static Pattern {
        pattern(&flesh::man(), &[Garment::new(cut, Vec3::splat(0.5), fit)])
    }

    #[test]
    fn every_new_cut_stands_off_the_skin_at_every_fit() {
        for cut in Cut::ALL.into_iter().filter(|cut| !ALL.contains(cut)) {
            for fit in Fit::ALL {
                let pattern = cut_in(cut, fit);
                assert!(pattern.triangles.len() > 150, "{cut:?} {fit:?} is {} triangles", pattern.triangles.len());
                let under = pattern.vertices.iter().filter(|v| v.off.length() < 0.0015).count();
                assert!(under * 40 < pattern.vertices.len(), "{under} of {} points of the {fit:?} {cut:?} are on the skin", pattern.vertices.len());
            }
        }
    }

    /// Clothes as they're worn, put on in order: what's on last is what each is a test of.
    fn outfits(sex: Sex) -> Vec<Vec<Garment>> {
        let on = |cuts: &[Cut]| cuts.iter().map(|&cut| Garment::new(cut, Vec3::splat(0.5), Fit::Fitted)).collect::<Vec<_>>();
        let mut worn: Vec<Vec<Garment>> = [Cut::Jeans, Cut::Jumper, Cut::Hoodie, Cut::Fleece, Cut::Polo, Cut::Uniform, Cut::Trainers, Cut::Boots].map(|cut| on(&[cut])).into();
        worn.extend([on(&[Cut::TShirt, Cut::Jeans, Cut::Coat]), on(&[Cut::Trainers, Cut::Jeans, Cut::Jumper, Cut::Overcoat]), on(&[Cut::Trousers, Cut::Polo, Cut::Vest]), on(&[Cut::Boots, Cut::Jeans])]);
        if sex == Sex::Female {
            worn.push(on(&[Cut::Bra, Cut::Leggings, Cut::Dress]));
        }
        worn
    }

    #[test]
    fn what_people_wear_is_whole_and_outside_them_on_every_shape_of_them() {
        for build in [Build::FIT_MAN, Build::WOMAN, Build { fat: 4, muscle: 0, ..Build::FIT_MAN }, Build { fat: 3, ..Build::WOMAN }] {
            let t = Template::of(&build);
            for worn in outfits(build.sex) {
                let made = pattern(&t, &worn);
                let cut = worn.last().unwrap().cut;
                let (vertices, cloth) = (&made.vertices, &made.triangles[..made.turned.start]);
                assert!(cloth.len() > 500, "{cut:?} on {build:?} is {} triangles", cloth.len());
                assert!(vertices.iter().all(|v| v.off.is_finite() && v.normal.is_normalized() && v.edge >= 0.0), "{cut:?} on {build:?} has a point that's nowhere");
                // an arm hangs against the hip, and each has the other's sleeve or side in it there; so do a fat man's thighs
                let clear = |v: &Vertex| match v.segment {
                    7..=9 | 13..=15 => v.rest.x.abs() > 0.2,
                    4..=6 | 10..=12 => (0.05..0.13).contains(&v.rest.x.abs()),
                    _ => v.rest.x.abs() < 0.13,
                };
                let deep = vertices.iter().filter(|v| clear(v) && t.quick.depth(v.rest + v.off) > 0.004).count();
                assert!(deep * 50 < vertices.len(), "{deep} of {} points of the {cut:?} are in {build:?}", vertices.len());
                // a point pulled out of it makes long thin triangles, and nothing's cut on a grid coarser than two centimeters
                let at = |i: u32| vertices[i as usize].rest + vertices[i as usize].off;
                let long = cloth.iter().filter(|t| at(t[0]).distance(at(t[1])).max(at(t[1]).distance(at(t[2]))) > 0.055).count();
                assert!(long * 400 < cloth.len(), "{long} of {} triangles of the {cut:?} on {build:?} are pulled out", cloth.len());
            }
        }
    }

    #[test]
    fn edges_are_where_they_are_cut_and_known_to_be() {
        let t = Template::of(&Build::FIT_MAN);
        let m = Landmarks::of(t.build);
        for cut in [Cut::Coat, Cut::Jumper, Cut::Hoodie, Cut::Polo, Cut::Jeans] {
            let made = pattern(&t, &[Garment::new(cut, Vec3::ONE, Fit::Fitted)]);
            let cloth: std::collections::HashSet<u32> = made.triangles[..made.turned.start].iter().flatten().copied().collect();
            let trunk = |v: &&Vertex| !matches!(v.segment, 7..=9 | 13..=15);
            let points = || cloth.iter().map(|&i| &made.vertices[i as usize]);
            let hem = points().filter(trunk).map(|v| (v.rest + v.off).y).fold(f32::MAX, f32::min);
            assert!((hem - cut.hem(&m)).abs() < 0.015, "the {cut:?} ends at {hem}, not {}", cut.hem(&m));
            if let Some(cuff) = cut.cuff(&m) {
                let ends = points().filter(|v| !trunk(v)).map(|v| (v.rest + v.off).y).fold(f32::MAX, f32::min);
                assert!((ends - cuff).abs() < 0.015, "its sleeves end at {ends}, not {cuff}");
            }
            // nothing at the hem, and more all the way in from it
            for v in points().filter(trunk).filter(|v| (0.0..0.15).contains(&((v.rest + v.off).y - hem)) && cut != Cut::Jeans) {
                let up = (v.rest + v.off).y - hem;
                assert!((v.edge - up).abs() < 0.03, "{up} up from the hem of the {cut:?} it's said to be {} in", v.edge);
            }
        }
    }

    #[test]
    fn a_collar_goes_round_the_neck_and_not_through_it() {
        for build in [Build::FIT_MAN, Build::WOMAN, Build { fat: 3, muscle: 1, ..Build::FIT_MAN }] {
            let t = Template::of(&build);
            for cut in [Cut::Shirt, Cut::Polo, Cut::Coat, Cut::Fleece, Cut::Hoodie, Cut::Overcoat] {
                let made = pattern(&t, &[Garment::new(cut, Vec3::ONE, Fit::Fitted)]);
                let sewn = &made.triangles[made.turned.end..];
                assert!(sewn.len() > 300, "the {cut:?} has no collar on {build:?}");
                let points: Vec<Vec3> = sewn.iter().flatten().map(|&i| made.vertices[i as usize].rest + made.vertices[i as usize].off).collect();
                let within = points.iter().filter(|&&p| t.quick.depth(p) > 0.002).count();
                assert!(within * 50 < points.len(), "{within} of {} points of the collar of the {cut:?} are in {build:?}", points.len());
                let behind = points.iter().filter(|p| p.z < -0.02 && p.x.abs() < 0.03).map(|p| p.y).fold(0.0, f32::max);
                assert!((1.46..1.6).contains(&behind), "the {cut:?}'s collar comes to {behind} behind the neck of {build:?}");
            }
        }
    }

    #[test]
    fn more_room_stands_further_off() {
        let mean = |fit| {
            let vertices = &cut_in(Cut::TShirt, fit).vertices;
            vertices.iter().map(|v| v.off.length()).sum::<f32>() / vertices.len() as f32
        };
        assert!(mean(Fit::Close) + 0.003 < mean(Fit::Fitted) && mean(Fit::Fitted) + 0.003 < mean(Fit::Loose));
    }

    #[test]
    fn a_layer_clears_what_is_under_it() {
        // hose are cut closer than briefs, so over them they have to stand off further where they meet
        let briefs = Garment::new(Cut::Briefs, Vec3::splat(0.5), Fit::Close);
        let hose = Garment::new(Cut::Hose, Vec3::splat(0.5), Fit::Close);
        let marks = Landmarks::of(Build::MAN);
        let under = layers_of(&flesh::man(), &[briefs]);
        let worn = Drape::over(flesh::man(), hose, &[briefs], None);
        let meeting: Vec<f32> = worn.vertices.iter().map(|v| v.rest + v.off).filter(|&at| briefs.cut.covers(&marks, segment_at(&marks, at), at) > LAYER_EDGE).map(|at| surface_over(&under, &marks, at)).collect();
        assert!(meeting.len() > 100, "only {} points meet", meeting.len());
        // outside the briefs' sheet, but for the odd point at the leg line, where the cut and the guess of which segment it's
        // on meet, and the grid (1.8 cm) puts a point a millimeter or two off
        let inside = meeting.iter().filter(|&&d| d > 0.0).count();
        assert!(inside * 8 < meeting.len(), "{inside} of {} points are in the briefs", meeting.len());
        assert!(worn.vertices.len() != Drape::over(flesh::man(), hose, &[], None).vertices.len());
        // a list in no order is cut as each would be alone
        assert_eq!(Drape::over(flesh::man(), briefs, &[hose], None).vertices.len(), Drape::over(flesh::man(), briefs, &[], None).vertices.len());
    }

    #[test]
    fn what_is_worn_over_a_garment_stops_it_swinging_out() {
        let (bones, group) = (vec![Mat4::IDENTITY; 16], vec![0; 16]);
        let mut worn = vec![Drape::over(flesh::man(), crate::cloth::SHIRT, &[], None), Drape::over(flesh::man(), crate::cloth::GAMBESON, &[crate::cloth::SHIRT], None)];
        Drape::layer(&mut worn);
        let mut alone = Drape::new(flesh::man(), crate::cloth::SHIRT, None);
        worn[0].step(&bones, &group, 1.0, Vec3::NEG_Y * 9.81, 1.0 / 60.0);
        alone.step(&bones, &group, 1.0, Vec3::NEG_Y * 9.81, 1.0 / 60.0);
        // round the hips and belly, which the jack covers
        let room = |d: &Drape| d.vertices.iter().zip(&d.hangs.slack).filter(|(v, _)| v.segment <= 1 && (0.85..1.1).contains(&(v.rest + v.off).y)).map(|(_, &s)| s).fold(0.0, f32::max);
        assert!(room(&alone) > 0.04, "alone it has {}", room(&alone));
        assert!(room(&worn[0]) < 0.01, "under the jack it has {}", room(&worn[0]));
    }

    #[test]
    fn a_skirt_below_the_hips_hangs_from_the_pelvis_alone_and_is_not_creased() {
        let marks = Landmarks::of(flesh::man().build);
        for cut in [Cut::Skirt, Cut::Dress] {
            let pattern = cut_in(cut, Fit::Fitted);
            // a cell (2 cm) clear of the hips, where the points in between take a bit of both sides
            let below: Vec<_> = pattern.vertices.iter().filter(|v| (v.rest + v.off).y < marks.hip - 0.02).collect();
            assert!(below.len() > 500, "{cut:?} has {} points below the hips", below.len());
            assert!(below.iter().all(|v| v.piece == 0 && v.blend == Blend::default()));
            // the front between the thighs is as smooth as it is over them: no triangle in the front of the skirt faces back
            let at = |i: u32| pattern.vertices[i as usize].rest + pattern.vertices[i as usize].off;
            let creased = pattern.triangles.iter().filter(|t| {
                let [a, b, c] = t.map(at);
                let centre = (a + b + c) / 3.0;
                centre.z > 0.05 && centre.x.abs() < 0.1 && (0.55..marks.hip).contains(&centre.y) && (b - a).cross(c - a).z < 0.0
            });
            assert_eq!(creased.count(), 0, "{cut:?} is creased");
        }
    }
}
