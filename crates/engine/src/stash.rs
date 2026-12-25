//! Places that open and shut with room in them for somebody: a chest freezer, a bin, a cupboard. Whoever's put in one and shut in
//! isn't seen, isn't found (see `witness`) and costs nothing till it's opened again.

use crate::context::{Context, ObjectId};
use crate::gait::{Pose, Skeleton};
use crate::grab;
use crate::human::{self, ELBOW, HIP, JOINT_COUNT, KNEE, LEFT, NECK, RIGHT, SHOULDER};
use crate::steady;
use glam::{Quat, Vec3};

/// How long a lid takes to swing, and somebody to be heaved in or out, s.
const SWINGS_IN: f32 = 0.55;
const HEAVED_IN: f32 = 1.1;
/// How near somebody's eyes have to be to it to work it, m.
const REACHES: f32 = 1.9;

pub struct Stash {
    pub name: &'static str,
    lid: ObjectId,
    /// A point on its hinge and the way that runs, and how far round it opens, rad.
    hinge: (Vec3, Vec3),
    opens: f32,
    /// The middle of the room in it and half its size, in its own axes, and how it's turned.
    inside: (Vec3, Vec3),
    turn: Quat,
    /// Where the lid is shut.
    shut: (Vec3, Quat),
    /// How far open it is, 0 to 1, and whether it's to be.
    open: f32,
    wanted: bool,
    heaving: Option<Heaving>,
}

/// Somebody on their way in or out.
struct Heaving {
    who: usize,
    from: Pose,
    to: Pose,
    gone: f32,
}

impl Stash {
    pub fn is_open(&self) -> bool {
        self.open > 0.5
    }

    fn holds(&self, at: Vec3) -> bool {
        let local = self.turn.inverse() * (at - self.inside.0);
        local.abs().cmplt(self.inside.1 + 0.08).all()
    }

    /// Which way is out of it, level: its lid's or its door's side is where whoever works it stands.
    fn front(&self) -> Vec3 {
        (self.turn * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z)
    }

    /// Folded up as small as they go: on their back along it with their knees drawn up, or sat if it's too tall and narrow for that.
    fn folded(&self, scale: f32) -> Pose {
        let half = self.inside.1;
        let floor = self.inside.0 - self.turn * Vec3::Y * half.y;
        let mut bends = [Quat::IDENTITY; JOINT_COUNT];
        for side in [LEFT, RIGHT] {
            bends[side + HIP] = Quat::from_rotation_x(-1.75);
            bends[side + KNEE] = Quat::from_rotation_x(2.25);
            bends[side + SHOULDER] = Quat::from_rotation_x(-0.55);
            bends[side + ELBOW] = Quat::from_rotation_x(-1.7);
        }
        bends[NECK] = Quat::from_rotation_x(0.5);
        if half.y > 0.65 {
            let back = self.turn * Vec3::Z * (half.z - 0.2).max(0.0);
            return Pose { hips: floor + Vec3::Y * 0.13 * scale - back, turn: self.turn * Quat::from_rotation_x(-0.12), bends };
        }
        let along = self.turn * if half.x > half.z { Vec3::X } else { Vec3::Z };
        // their back to the floor of it, and their head to one end
        let lying = Quat::from_mat3(&glam::Mat3::from_cols(along.cross(Vec3::Y), along, Vec3::Y));
        Pose { hips: floor + Vec3::Y * 0.13 * scale - along * 0.33 * scale, turn: lying, bends }
    }

    /// Laid out on the floor in front of it.
    fn laid_out(&self, ctx: &Context, scale: f32) -> Pose {
        let half = self.inside.1;
        let at = self.inside.0 + self.front() * (half.z + 0.75);
        let floor = ctx.world.raycast_filtered(at.with_y(self.inside.0.y + half.y), Vec3::NEG_Y, 4.0, |_, b| !b.is_dynamic()).map_or(at.y - half.y, |hit| hit.point.y);
        let along = self.turn * Vec3::X;
        Pose { hips: at.with_y(floor + 0.13 * scale) - along * 0.4, turn: Quat::from_mat3(&glam::Mat3::from_cols(along.cross(Vec3::Y), along, Vec3::Y)), bends: [Quat::IDENTITY; JOINT_COUNT] }
    }
}

impl Context {
    /// Adds somewhere to put somebody. `lid` is a kinematic body of its own, built shut, which swings `opens` radians round `hinge`,
    /// a point on it and the way it runs; `inside` is the middle of the room in it and half its size, in axes turned `turn`, with
    /// +Z the way out.
    pub fn add_stash(&mut self, name: &'static str, lid: ObjectId, hinge: (Vec3, Vec3), opens: f32, inside: (Vec3, Vec3), turn: Quat) -> usize {
        let shut = self.objects.get(lid).and_then(|o| o.body).and_then(|b| self.world.body(b)).map_or((inside.0, turn), |b| (b.position, b.rotation));
        self.stashes.push(Stash { name, lid, hinge, opens, inside, turn, shut, open: 0.0, wanted: false, heaving: None });
        self.stashes.len() - 1
    }

    pub fn stashes(&self) -> &[Stash] {
        &self.stashes
    }

    /// The one somebody at `eye` looking along `look` could work.
    pub fn stash_near(&self, eye: Vec3, look: Vec3) -> Option<usize> {
        let near = |stash: &Stash| {
            // where the view goes nearest the middle of it, as far off as an arm and a lean
            let to = stash.inside.0 - eye;
            let along = to.dot(look).clamp(0.0, REACHES);
            let local = (stash.turn.inverse() * (eye + look * along - stash.inside.0)).abs() - stash.inside.1;
            let off = local.max(Vec3::ZERO).length();
            (off < 0.35 && to.length() < REACHES + stash.inside.1.length() * 0.5).then_some(off)
        };
        self.stashes.iter().enumerate().filter_map(|(k, s)| Some((k, near(s)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|s| s.0)
    }

    /// Whoever's in it.
    pub fn stashed(&self, which: usize) -> Vec<usize> {
        let stash = &self.stashes[which];
        (0..self.humans.len()).filter(|&h| !self.humans[h].gone && human::part(self, h, 1).is_some_and(|(_, belly)| stash.holds(belly.position))).collect()
    }

    /// Whom `by` has hold of who could be put in: not somebody who's up and about.
    fn could_go_in(&self, by: usize) -> Option<usize> {
        let who = self.humans.get(by)?.grab.as_ref()?.person?;
        self.humans[who].limp.then_some(who)
    }

    /// What working it would do for `by`.
    pub fn stash_says(&self, which: usize, by: usize) -> String {
        let stash = &self.stashes[which];
        match () {
            _ if !stash.wanted => format!("open the {}", stash.name),
            _ if self.could_go_in(by).is_some() => format!("put them in the {}", stash.name),
            _ => format!("shut the {}", stash.name),
        }
    }

    /// Opens it, puts in whoever `by` has hold of, or shuts it.
    pub fn work_stash(&mut self, which: usize, by: usize) {
        if self.stashes[which].heaving.is_some() {
            return;
        }
        match self.could_go_in(by).filter(|_| self.stashes[which].wanted) {
            Some(who) => {
                grab::let_go(self, by, None);
                let to = self.stashes[which].folded(self.humans[who].flesh.scale);
                self.heave(which, who, to);
            }
            None => self.stashes[which].wanted ^= true,
        }
    }

    /// Heaves whoever's in it out on to the floor in front. False if it's shut or there's nobody.
    pub fn empty_stash(&mut self, which: usize) -> bool {
        let Some(&who) = self.stashed(which).first().filter(|_| self.stashes[which].is_open() && self.stashes[which].heaving.is_none()) else { return false };
        let to = self.stashes[which].laid_out(self, self.humans[who].flesh.scale);
        self.heave(which, who, to);
        true
    }

    fn heave(&mut self, which: usize, who: usize, to: Pose) {
        let bodies = steady::trunk_and_all(self, who);
        let from = steady::lying(self, who, &bodies);
        steady::let_through(self, who, true);
        self.stashes[which].heaving = Some(Heaving { who, from, to, gone: 0.0 });
    }

    /// Puts somebody who's in one out of sight, or back.
    fn stow(&mut self, h: usize, away: bool) {
        self.humans[h].stowed = away;
        let coarse = self.humans[h].coarse;
        let flesh = &self.humans[h].flesh;
        let drawn: Vec<ObjectId> = [flesh.mesh, flesh.walls_object].into_iter().chain(flesh.clothes.iter().filter_map(|w| w.object)).collect();
        for id in drawn {
            if let Some(object) = self.objects.get_mut(id) {
                object.hidden = away || coarse;
            }
        }
    }

    /// The one somebody's folded up in, if they are.
    pub(crate) fn stash_of(&self, h: usize) -> Option<usize> {
        let (_, belly) = human::part(self, h, 1).filter(|(_, belly)| belly.untouched)?;
        self.stashes.iter().position(|s| s.heaving.is_none() && s.holds(belly.position))
    }
}

/// One step of every lid on its way and everybody being heaved in or out.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    for which in 0..ctx.stashes.len() {
        heave_on(ctx, which, dt);
        let stash = &ctx.stashes[which];
        let lid = ctx.objects.get(stash.lid).and_then(|o| o.body);
        // smashed, it hides nobody
        let gone = lid.is_none();
        let (was, to) = (stash.open, if stash.wanted || gone || stash.heaving.is_some() { 1.0 } else { 0.0 });
        if was == to {
            if let Some(body) = lid.and_then(|b| ctx.world.body_mut(b)).filter(|b| b.linear_velocity != Vec3::ZERO || b.angular_velocity != Vec3::ZERO) {
                (body.linear_velocity, body.angular_velocity) = (Vec3::ZERO, Vec3::ZERO);
            }
            continue;
        }
        if was == 0.0 {
            // on its way open, whoever was shut in is there to be seen again
            for h in 0..ctx.humans.len() {
                if ctx.humans[h].stowed && human::part(ctx, h, 1).is_some_and(|(_, belly)| ctx.stashes[which].holds(belly.position)) {
                    ctx.stow(h, false);
                }
            }
        }
        let stash = &mut ctx.stashes[which];
        stash.open = (was + (to - was).signum() * dt / SWINGS_IN).clamp(0.0, 1.0);
        let place = |open: f32| {
            let t = open * open * (3.0 - 2.0 * open);
            let swung = Quat::from_axis_angle(stash.hinge.1.normalize_or(Vec3::X), stash.opens * t);
            (stash.hinge.0 + swung * (stash.shut.0 - stash.hinge.0), swung * stash.shut.1)
        };
        let ((from, turned), (at, turn), open) = (place(was), place(stash.open), stash.open);
        if let Some(body) = lid.and_then(|b| ctx.world.body_mut(b)) {
            (body.position, body.rotation) = (from, turned);
            (body.linear_velocity, body.angular_velocity) = ((at - from) / dt, human::turn_to(turned, turn) / dt);
            // open, it gives way to whoever's in front of it and doesn't hit them in the face
            body.untouched = open > 0.0;
        }
        if open == 0.0 {
            // only somebody who can't get out again is out of the way; anybody else can still be heard in there
            for h in ctx.stashed(which) {
                if ctx.humans[h].limp {
                    ctx.stow(h, true);
                }
            }
        }
    }
}

fn heave_on(ctx: &mut Context, which: usize, dt: f32) {
    let Some(mut heaving) = ctx.stashes[which].heaving.take() else { return };
    let who = heaving.who;
    let was = heaving.gone;
    heaving.gone = (was + dt).min(HEAVED_IN);
    let (scale, build) = (ctx.humans[who].flesh.scale, ctx.humans[who].flesh.template.build);
    // up over the edge of it on the way
    let rim = ctx.stashes[which].inside.0.y + ctx.stashes[which].inside.1.y + 0.3 * scale;
    let tall = ctx.stashes[which].inside.1.y > 0.65;
    let over = if tall { 0.0 } else { (rim - heaving.from.hips.y.max(heaving.to.hips.y)).max(0.0) };
    let pose = |t: f32| {
        let t = (t / HEAVED_IN).clamp(0.0, 1.0);
        let eased = t * t * (3.0 - 2.0 * t);
        let mut pose = heaving.from.mix(&heaving.to, eased);
        pose.hips.y += over * (std::f32::consts::PI * t).sin();
        pose
    };
    let [now, before] = [heaving.gone, was].map(pose).map(|pose| Skeleton::of(&build).placed(pose.hips, pose.turn, &pose.bends, scale));
    let joined = steady::trunk_and_all(ctx, who);
    human::place_those(ctx, who, &now, &before, dt, |body| joined.contains(&body));
    if heaving.gone < HEAVED_IN {
        ctx.stashes[which].heaving = Some(heaving);
        return;
    }
    // folded up in there they're left just as they are and touching nothing: a knee against a side as thin as a freezer's had it off
    let stays = ctx.stashes[which].holds(heaving.to.hips);
    if !stays {
        steady::let_through(ctx, who, false);
    }
    for body in joined {
        if let Some(body) = ctx.world.body_mut(body) {
            (body.linear_velocity, body.angular_velocity) = (Vec3::ZERO, Vec3::ZERO);
            if stays {
                body.sleep();
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::build::Build;
    use crate::human::Person;
    use crate::player::{Intent, Player};
    use glengine_physics::{Body, BodyHandle, Shape};
    use glengine_render::Material;

    fn go_on(ctx: &mut Context, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            ctx.step_physics(1.0 / 60.0);
            ctx.time += 1.0 / 60.0;
        }
    }

    /// A chest 1.6 m long inside with its lid on top, hinged at the back, at the origin with +Z the way out.
    fn chest(ctx: &mut Context) -> usize {
        let half = Vec3::new(0.8, 0.32, 0.32);
        let middle = Vec3::Y * 0.5;
        let mut wall = |at: Vec3, half: Vec3| ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(at), Material::STEEL);
        wall(Vec3::new(0.0, -0.5, 0.0), Vec3::new(12.0, 0.5, 12.0));
        wall(middle - Vec3::Y * (half.y + 0.05), Vec3::new(half.x + 0.1, 0.05, half.z + 0.1));
        for side in [-1.0, 1.0] {
            wall(middle + Vec3::X * side * (half.x + 0.05), Vec3::new(0.05, half.y, half.z + 0.1));
            wall(middle + Vec3::Z * side * (half.z + 0.05), Vec3::new(half.x, half.y, 0.05));
        }
        let lid = ctx.spawn(Body::new_kinematic(Shape::cuboid(Vec3::new(half.x + 0.1, 0.03, half.z + 0.1))).with_position(middle + Vec3::Y * (half.y + 0.03)), Material::STEEL);
        ctx.add_stash("chest freezer", lid, (middle + Vec3::new(0.0, half.y, -half.z - 0.1), Vec3::X), -1.4, (middle, half), Quat::IDENTITY)
    }

    #[test]
    fn a_body_shut_in_a_freezer_isnt_seen_and_costs_nothing_and_is_found_once_its_open() {
        Context::with_hidden(|ctx| {
            let freezer = chest(ctx);
            let mut player = Player::spawn(ctx, Vec3::new(0.0, 0.0, 1.0), 0.0);
            player.train(ctx);
            let body = human::spawn_human(ctx, Vec3::new(1.6, 0.0, 1.2), 0.0, 1.75, 75.0);
            ctx.humans[body].vitals.die("a test");
            go_on(ctx, 2.0);
            let me = player.human;
            assert!(ctx.stash_says(freezer, me).starts_with("open"));
            ctx.work_stash(freezer, me);
            go_on(ctx, 1.0);
            assert!(ctx.stashes()[freezer].is_open());
            let ankle = ctx.objects.get(ctx.humans[body].parts[6]).unwrap().body.unwrap();
            let at = ctx.world.body(ankle).unwrap().position;
            assert!(grab::take_hold(ctx, me, ankle, at, 0.0));
            assert_eq!(ctx.stash_says(freezer, me), "put them in the chest freezer");
            ctx.work_stash(freezer, me);
            go_on(ctx, 2.0);
            assert_eq!(ctx.stashed(freezer), vec![body]);
            ctx.work_stash(freezer, me);
            go_on(ctx, 1.0);
            assert!(!ctx.stashes()[freezer].is_open() && ctx.humans[body].stowed);
            let theirs: Vec<BodyHandle> = ctx.humans[body].parts.iter().filter_map(|&p| ctx.objects.get(p)?.body).collect();
            assert!(!ctx.world.awake().iter().any(|b| theirs.contains(b)), "still being worked out in there");
            // somebody stood right over it, looking
            ctx.spawn_puppet(Person::new(Build::MAN, 1.75, 4), Vec3::new(0.4, 0.0, 0.8), std::f32::consts::PI);
            go_on(ctx, 3.0);
            assert!(!ctx.deeds()[0].known(), "{:?}", ctx.news(0));
            ctx.work_stash(freezer, me);
            go_on(ctx, 2.0);
            assert!(!ctx.humans[body].stowed && ctx.deeds()[0].found.is_some(), "open, and nobody saw them");
            player.update(ctx, Intent::default(), 1.0 / 60.0);
        });
    }
}
