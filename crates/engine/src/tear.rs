//! People coming apart anywhere. What holds someone together at any slice through them is added up from
//! the tissue there, less every cut and hole that has been through it, so a limb parts where it's
//! weakest rather than at a joint, and what one blow started another can finish. Where they part, each
//! tissue goes its own way: muscle springs back, bone snaps jagged or comes away whole, skin rips ragged.

use crate::carve::{self, Carve, Shape};
use crate::cells::CELL;
use crate::context::Context;
use crate::flesh::{self, Flesh};
use crate::human::{SOFT_TISSUE_ROOM, JOINT_COUNT};
use crate::injury::Harm;
use crate::meshing::noise;
use glam::Vec3;
use glengine_physics::{BodyHandle, BrokenJoint, JointDesc, JointHandle, Rng};
use glengine_render::{Tissue, fat_depth};

/// How near an old notch a blow has to land to carry on with it, and the share of the first blow that
/// went into the bone rather than bouncing off.
const NOTCH_REACH: f32 = 0.015;
const NOTCH_SHARE: f32 = 0.7;

/// Two halves of what was one piece, with the bone between them gone, hanging by what's left.
pub(crate) struct Link {
    /// From the half behind the break to the one in front.
    pub(crate) joint: JointHandle,
    pub(crate) face: Face,
    /// The segment they're both of.
    pub(crate) segment: usize,
}

/// Where someone has come, or is coming, apart: near the plane n·p = d, but not flat.
#[derive(Clone, Copy)]
pub(crate) struct Face {
    pub(crate) n: Vec3,
    pub(crate) d: f32,
    /// 0 sliced clean, 1 ripped.
    pub(crate) torn: f32,
    /// How far along n from the plane the bone parted instead, m: a bone pulled out of its socket, or
    /// broken short of where the flesh gave.
    pub(crate) bone: f32,
    pub(crate) seed: u32,
}

impl Face {
    pub(crate) fn ripped(n: Vec3, d: f32, seed: u64) -> Face {
        Face { n, d, torn: 1.0, bone: 0.0, seed: seed as u32 }
    }

    /// How far out of the plane the skin parts over `p`.
    pub(crate) fn skin(&self, p: Vec3) -> f32 {
        let p = p - self.n * (self.n.dot(p) - self.d);
        self.torn * (0.016 * noise(p * 28.0, self.seed) + 0.005 * noise(p * 95.0, self.seed ^ 77))
    }

    /// The same for what's under it, `depth` in, on the side in front of the plane or behind it. Cut muscle
    /// shortens by a centimeter or more and drags the fat with it; torn, it goes to strands; tendons
    /// are strung out of the muscle they came from; a broken bone ends in spikes.
    pub(crate) fn under(&self, p: Vec3, tissue: Tissue, depth: f32, front: bool) -> f32 {
        let back = if front { 1.0 } else { -1.0 };
        let rough = |cells: f32, salt: u32| noise(p * cells, self.seed ^ salt);
        let within = (depth / fat_depth(p)).clamp(0.0, 1.0);
        let shift = match tissue {
            Tissue::Bone | Tissue::SpongyBone | Tissue::Cartilage | Tissue::Tooth => {
                return self.bone + self.torn * (0.007 * rough(140.0, 5) + 0.005 * rough(60.0, 6));
            }
            Tissue::Tendon | Tissue::Nerve | Tissue::Artery | Tissue::Vein => {
                // Keep a short tag on one side while clearing past it on the other so parted strands don't span the gap.
                let q = p - self.n * (self.n.dot(p) - self.d);
                let tag = 0.002 + 0.004 * self.torn * (0.5 + 0.5 * rough(200.0, 7)).clamp(0.0, 1.0);
                if (noise(q * 35.0, self.seed ^ 13) >= 0.0) == front {
                    back * tag
                } else {
                    back * (0.008 + self.torn * (0.006 + 0.004 * rough(140.0, 14).abs()))
                }
            }
            Tissue::Skin | Tissue::Fat => back * within * 0.003 + self.torn * 0.004 * rough(110.0, 8),
            Tissue::Muscle => back * (0.009 + 0.005 * rough(22.0, 9)) + self.torn * (0.009 * rough(170.0, 10) + 0.008 * rough(45.0, 11)),
            _ => back * 0.003 + self.torn * 0.01 * rough(70.0, 12),
        };
        self.skin(p) * (1.0 - 0.5 * within) + shift * within
    }
}

/// What each tissue takes to pull apart along a limb, Pa: cortical bone about 120 MPa in tension and spongy
/// bone a few, tendon 50 to 100, living muscle at rest a few hundred kPa (the strength is in the sheaths
/// round it), organs tens of kPa.
fn strength_of(tissue: Tissue) -> f32 {
    match tissue {
        Tissue::Bone => 1.2e8,
        Tissue::SpongyBone => 8e6,
        Tissue::Tooth => 4e7,
        Tissue::Tendon => 6e7,
        Tissue::Cartilage | Tissue::Disc => 4e6,
        Tissue::Nerve | Tissue::Airway | Tissue::Esophagus => 1.5e6,
        Tissue::Artery | Tissue::Vein => 1.5e6,
        Tissue::Muscle | Tissue::Tongue => 3e5,
        Tissue::Fat => 2e4,
        _ => 5e4,
    }
}
/// Skin is about 2 mm thick and takes 21.6 MPa (Ní Annaidh 2012), so this is what each meter of it
/// round a slice takes, N.
pub(crate) const SKIN_HOLDS: f32 = 43_000.0;

/// What's left holding two sides of a slice together: soft tissue and bone, N, and the share of the slice
/// nothing has been through.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Hold {
    pub(crate) soft: f32,
    pub(crate) bone: f32,
    pub(crate) left: f32,
}

impl Flesh {
    /// What holds `segment` together across the plane n·p = d (template frame), or only its piece `k`.
    pub(crate) fn hold(&self, segment: usize, k: Option<usize>, n: Vec3, d: f32) -> Hold {
        let cells = &self.template.cells;
        let held = self.held[segment].as_ref();
        let area = (CELL * self.scale).powi(2);
        let (mut hold, mut all, mut left) = (Hold::default(), 0, 0);
        // one layer of them, if it's straight across
        let (mut low, mut high) = cells.within[segment];
        for axis in (0..3).filter(|&axis| n[axis].abs() > 0.9999) {
            (low[axis], high[axis]) = (d / n[axis] - CELL, d / n[axis] + CELL);
        }
        for c in cells.in_box(segment, low, high) {
            let (p, cell) = (cells.middle(segment, c), &cells.of[segment][c]);
            if (n.dot(p) - d).abs() > CELL * 0.5 || k.is_some_and(|k| held.map_or(segment, |held| held.owner[c] as usize) != k) {
                continue;
            }
            all += 1;
            if held.is_some_and(|held| held.gone[c]) || self.local_carves(segment, p).any(|w| w.concerns(segment, c) && w.spoils(p, cell.tissue, cell.depth)) {
                continue;
            }
            left += 1;
            let holds = strength_of(cell.tissue) * area;
            if matches!(cell.tissue, Tissue::Bone | Tissue::SpongyBone) {
                hold.bone += holds;
            } else {
                hold.soft += holds;
            }
            if cell.depth < CELL {
                // there are no cells in the outermost 1.5 mm
                hold.soft += SKIN_HOLDS * CELL * CELL / (CELL - 0.0015) * self.scale;
            }
        }
        // a plane that misses the piece has had nothing through it
        hold.left = if all == 0 { 1.0 } else { left as f32 / all as f32 };
        hold
    }

    pub(crate) fn notch(&mut self, at: Vec3, force: f32) {
        const MAX_NOTCHES: usize = 128;
        if self.notches.len() == MAX_NOTCHES {
            self.notches.pop_front();
        }
        self.notches.push_back((at, force));
    }

    /// How much of the blows that stopped in the bone round `p` count towards getting through it.
    pub(crate) fn notched(&self, p: Vec3) -> f32 {
        self.notches.iter().filter(|(at, _)| at.distance(p) < NOTCH_REACH).map(|(_, force)| force * NOTCH_SHARE).sum()
    }
}

/// The way a segment runs, in the standing frame: everything's upright but the feet.
pub(crate) fn runs(segment: usize) -> Vec3 {
    if matches!(segment, 6 | 12) { Vec3::Z } else { Vec3::Y }
}

fn piece_of(ctx: &Context, h: usize, body: BodyHandle) -> Option<usize> {
    ctx.humans[h].flesh.pieces.iter().position(|p| ctx.objects.get(p.object).and_then(|o| o.body) == Some(body))
}

fn body_of(ctx: &Context, h: usize, piece: usize) -> Option<BodyHandle> {
    ctx.objects.get(ctx.humans[h].flesh.pieces.get(piece)?.object)?.body
}

/// Splits piece `k` at `face` with the skin still going across. Returns its far half and the face, the right way
/// round for `k` to be behind it. Nothing has opened up yet.
pub(crate) fn split(ctx: &mut Context, h: usize, k: usize, face: Face) -> Option<(usize, Face)> {
    let flesh = &ctx.humans[h].flesh;
    let cells = &flesh.template.cells;
    let segment = flesh.pieces[k].segment;
    let mut halves = [Vec::new(), Vec::new()];
    for c in 0..cells.of[segment].len() {
        if flesh.held[segment].as_ref().map_or(k == segment, |held| held.owner[c] as usize == k && !held.gone[c]) {
            halves[(face.n.dot(cells.middle(segment, c)) > face.d) as usize].push(c as u32);
        }
    }
    if halves.iter().any(|half| half.len() < carve::SHRED) {
        return None;
    }
    let mut halves = Vec::from(halves);
    let swapped = carve::root_first(&flesh.template, &mut halves, segment, k);
    let face = if swapped { Face { n: -face.n, d: -face.d, bone: -face.bone, ..face } } else { face };
    let front = *carve::divide(ctx, h, k, halves, true).first()?;
    ctx.humans[h].flesh.bend_skin(k as u32, front as u32, face.n, face.d, flesh::BREAK_BEND);
    Some((front, face))
}

/// Parts `pieces` at `face`. Returns what came off.
fn rip(ctx: &mut Context, h: usize, pieces: &[usize], face: Face) -> Vec<usize> {
    let flesh = &ctx.humans[h].flesh;
    let bones = if face.bone.abs() > 0.004 { flesh.template.bones_of(flesh.pieces[pieces[0]].segment) } else { Vec::new() };
    let carve = Carve::new(flesh, pieces, None, Shape::Rip { face, bones }, face.seed as u64);
    carve::open(ctx, h, carve, Some(Harm::TornApart))
}

/// Leaves pieces `behind` and `front` of one segment hanging by the soft tissue left at `face`.
pub(crate) fn hang(ctx: &mut Context, h: usize, behind: usize, front: usize, face: Face) {
    let flesh = &ctx.humans[h].flesh;
    let segment = flesh.pieces[behind].segment;
    let hold = flesh.hold(segment, None, face.n, face.d);
    let (Some(a), Some(b)) = (body_of(ctx, h, behind), body_of(ctx, h, front)) else { return };
    let piece = &flesh.pieces[behind];
    // it hangs from the middle of what's still whole, which is off to one side of a limb half cut through
    let (mut middle, mut count) = (Vec3::ZERO, 0.0);
    let cells = &flesh.template.cells;
    for c in 0..cells.of[segment].len() {
        let p = cells.middle(segment, c);
        if (face.n.dot(p) - face.d).abs() < CELL * 0.5 && !flesh.spoiled(p) {
            middle += p;
            count += 1.0;
        }
    }
    if count == 0.0 {
        return;
    }
    let Some(body) = ctx.world.body(a) else { return };
    let point = body.to_world(middle / count * flesh.scale - piece.origin);
    let limb = body.rotation * runs(segment);
    let loose = JointDesc::ball(point).cone(limb, 0.85 + 0.55 * (1.0 - hold.left)).twist(-0.65, 0.65).damping(0.4 * hold.left.max(0.1)).stretches(hold.soft, SOFT_TISSUE_ROOM);
    if let Some(joint) = ctx.world.add_joint(a, b, loose) {
        let human = &mut ctx.humans[h];
        human.joints.push(joint);
        human.links.push(Link { joint, face, segment });
    }
}

/// Someone's piece `k` has had something through it along n·p = d. If that leaves no bone across it and
/// not much else, the far side hangs by what is left, or comes away if a blow of `force` N·s, which is over
/// in a twentieth of a second or so, is more than that can take. Returns the new piece.
pub(crate) fn weaken(ctx: &mut Context, h: usize, k: usize, n: Vec3, d: f32, force: f32) -> Option<usize> {
    let flesh = &ctx.humans[h].flesh;
    let hold = flesh.hold(flesh.pieces[k].segment, Some(k), n, d);
    if hold.bone > 2500.0 || hold.left > 0.55 {
        return None;
    }
    let face = Face { torn: 0.5, ..Face::ripped(n, d, ctx.next_seed()) };
    if hold.soft < force * 20.0 {
        return rip(ctx, h, &[k], face).first().copied();
    }
    let (front, face) = split(ctx, h, k, Face { torn: 0.8, ..face })?;
    hang(ctx, h, k, front, face);
    Some(front)
}

/// Works out again what each half-parted limb hangs by, after more has been done to it.
pub(crate) fn loosen(ctx: &mut Context, h: usize) {
    for i in (0..ctx.humans[h].links.len()).rev() {
        let human = &ctx.humans[h];
        let link = &human.links[i];
        let hold = human.flesh.hold(link.segment, None, link.face.n, link.face.d);
        if hold.left < 0.04 {
            let_part(ctx, h, i);
        } else if let Some(joint) = ctx.world.joint_mut(link.joint) {
            joint.weaken(hold.soft);
        }
    }
}

/// Lets go what link `i` was holding.
fn let_part(ctx: &mut Context, h: usize, i: usize) {
    let link = ctx.humans[h].links.swap_remove(i);
    ctx.humans[h].joints.retain(|&j| j != link.joint);
    if let Some(joint) = ctx.world.remove_joint(link.joint) {
        part(ctx, h, &link, joint.a, joint.b);
    }
}

fn part(ctx: &mut Context, h: usize, link: &Link, behind: BodyHandle, front: BodyHandle) {
    if let (Some(behind), Some(front)) = (piece_of(ctx, h, behind), piece_of(ctx, h, front)) {
        rip(ctx, h, &[behind, front], Face { torn: link.face.torn.max(0.9), ..link.face });
    }
}

/// What a broken-off limb was hanging by has given way. False if `broken` isn't one of those.
pub(crate) fn came_apart(ctx: &mut Context, broken: &BrokenJoint) -> bool {
    let Some((h, i)) = ctx.humans.iter().enumerate().find_map(|(h, p)| Some((h, p.links.iter().position(|l| l.joint == broken.handle)?))) else { return false };
    let link = ctx.humans[h].links.swap_remove(i);
    ctx.humans[h].joints.retain(|&j| j != link.joint);
    part(ctx, h, &link, broken.a, broken.b);
    true
}

/// A blast pushing at `force` N on one of someone's pieces rips off what it hangs by, if that's less.
/// Blast takes limbs off through the shaft of the bone far more often than at a joint (Hull 1996): the
/// shock breaks the bone and the wind behind it pulls the rest away.
pub(crate) fn blown(ctx: &mut Context, h: usize, force: f32) {
    let human = &ctx.humans[h];
    let gone = (0..human.links.len()).rev().find(|&i| human.flesh.hold(human.links[i].segment, None, human.links[i].face.n, human.links[i].face.d).soft < force);
    if let Some(i) = gone {
        let_part(ctx, h, i);
    }
}

/// The soft tissue round dislocated joint `i` has given way, and the limb goes: at its weakest slice
/// within a hand's breadth of the joint, with the end of its bone sticking out where it left the socket.
/// What's left of the segment above the tear stays on the stump.
pub(crate) fn pull_off(ctx: &mut Context, h: usize, i: usize, broken: &BrokenJoint) -> bool {
    let (_, child, spec) = &crate::human::joint_specs()[i];
    let segment_on = |body| piece_of(ctx, h, body).map(|k| ctx.humans[h].flesh.pieces[k].segment);
    let (parent, limb) = if segment_on(broken.b) == Some(*child) { (broken.a, broken.b) } else { (broken.b, broken.a) };
    let Some(k) = piece_of(ctx, h, limb) else { return false };
    let flesh = &ctx.humans[h].flesh;
    let piece = &flesh.pieces[k];
    let (segment, anchor) = (piece.segment, spec.anchor);
    let away = runs(segment) * (runs(segment).dot(piece.origin / flesh.scale - anchor)).signum();
    let mut rng = Rng::new(ctx.next_seed());
    let flesh = &ctx.humans[h].flesh;
    let Some((offset, n)) = (1..=5)
        .map(|step| {
            // nobody's built quite evenly, and nothing pulls quite straight
            let n = (away + rng.unit_vector() * 0.25).normalize();
            let offset = 0.018 * step as f32 + rng.range(-0.006, 0.006);
            let hold = flesh.hold(segment, Some(k), n, n.dot(anchor + away * offset));
            (hold.soft * rng.range(0.85, 1.15), offset, n)
        })
        .filter(|s| s.0 > 0.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, offset, n)| (offset, n))
    else {
        return false;
    };
    let face = Face { bone: -offset, ..Face::ripped(n, n.dot(anchor + away * offset), rng.next_u64()) };
    if rip(ctx, h, &[k], face).is_empty() {
        return false;
    }
    let Some(stump) = body_of(ctx, h, k) else { return false };
    let at = ctx.world.body(stump).map_or(Vec3::ZERO, |b| b.position);
    if let Some(joint) = ctx.world.add_joint(parent, stump, JointDesc::weld(at)) {
        ctx.humans[h].joints[i.min(JOINT_COUNT - 1)] = joint;
    }
    ctx.gore.burst(at, 0.6);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flesh::tests::whole_flesh;

    const THIGH: usize = 4;

    #[test]
    fn notches_keep_recent_hits() {
        let mut flesh = whole_flesh();
        flesh.notch(Vec3::ZERO, 10.0);
        for _ in 0..128 {
            flesh.notch(Vec3::X, 1.0);
        }
        assert_eq!(flesh.notched(Vec3::ZERO), 0.0);
        assert!(flesh.notched(Vec3::X) > 0.0);
        assert_eq!(flesh.notches.len(), 128);
    }

    #[test]
    fn an_invalid_transform_does_not_spread_across_a_joint() {
        let invalid = glam::Mat4::from_translation(Vec3::splat(f32::NAN));
        let mut transforms = [Some(invalid), Some(glam::Mat4::IDENTITY)];
        Flesh::close_up(&mut transforms, &[(0, 1, Vec3::ZERO, Vec3::ZERO)], &[]);
        assert_eq!(transforms[1], Some(glam::Mat4::IDENTITY));
        let placements = whole_flesh().placements(&transforms);
        assert!(placements[0].is_none());
        assert!(placements[1].unwrap().is_finite());
    }

    #[test]
    fn a_thigh_holds_about_what_thighs_do() {
        let hold = whole_flesh().hold(THIGH, None, Vec3::Y, 0.7);
        // skin takes most of what isn't bone; a couple of tonnes hangs from a leg before it comes off
        assert!((12e3..45e3).contains(&hold.soft), "soft tissue holds {:.0} N", hold.soft);
        assert!((15e3..120e3).contains(&hold.bone), "the femur holds {:.0} N", hold.bone);
        assert_eq!(hold.left, 1.0);
    }

    #[test]
    fn cuts_add_up() {
        let mut flesh = whole_flesh();
        let slit = |flesh: &mut Flesh, z_from: f32, z_to: f32| {
            let quad = [Vec3::new(-0.1, 0.7, z_from), Vec3::new(0.3, 0.7, z_from), Vec3::new(0.3, 0.7, z_to), Vec3::new(-0.1, 0.7, z_to)];
            let carve = Carve::new(flesh, &[THIGH], None, Shape::Gash { quad, n: Vec3::Y }, 1);
            flesh.record_carve(carve);
            flesh.hold(THIGH, None, Vec3::Y, 0.7).left
        };
        let once = slit(&mut flesh, 0.02, 0.2);
        let twice = slit(&mut flesh, -0.03, 0.02);
        assert!(once < 0.8 && twice < once - 0.1, "{once} left after one cut, {twice} after two");
        let left = slit(&mut flesh, -0.2, -0.03);
        assert!(left < 0.02, "{left} left after three");
        assert_eq!(flesh.hold(THIGH, None, Vec3::Y, 0.6).left, 1.0, "a hand's breadth away nothing's changed");
    }

    #[test]
    fn a_notched_bone_takes_less() {
        let mut flesh = whole_flesh();
        let at = Vec3::new(0.09, 0.7, 0.0);
        flesh.notch(at, 40.0);
        assert!((flesh.notched(at) - 28.0).abs() < 0.01);
        assert_eq!(flesh.notched(at + Vec3::Y * 0.05), 0.0);
    }

    #[test]
    fn no_two_tears_are_alike() {
        let p = Vec3::new(0.1, 0.7, 0.03);
        let heights: Vec<f32> = (0..8).map(|seed| Face::ripped(Vec3::Y, 0.7, seed).skin(p)).collect();
        assert!(heights.windows(2).all(|w| w[0] != w[1]), "{heights:?}");
        assert!(heights.iter().all(|h| h.abs() < 0.025), "{heights:?}");
    }
}
