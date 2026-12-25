//! `--close <dir> <name>`: one of `wounds`' cases alone on bare ground, the same every run, for pictures that are
//! compared before and after a change. The whole of them, then each opening in the skin across about a third of
//! the frame, as it's made, 2 s on, 10 s on and an hour on, at a scale that's printed, and its rim at 8 pixels to
//! the millimeter where that's closer, since a long cut's width can't be judged with all its length in view. One
//! case to a run, so none depends on what another left behind; `tools/shots.py` runs them all.
//! `--views <dir>`: two pictures of the town from set places, the same every run.

use crate::wounds::{cases, indoors, room, stand, vinyl, Case, ROOM_YAW};
use glengine::glam::{Quat, Vec3};
use glengine::*;
use std::path::PathBuf;

/// Frames at two steps each: a second stood still, then the wound.
const WOUND: usize = 30;
/// Frames after the wound that pictures are taken from, and what each lot is called.
const TAKEN: [(usize, &str); 4] = [(5, "fresh"), (60, "2s"), (300, "10s"), (HOUR + 2, "1h")];
/// The frame after the wound at which the rest of an hour goes by at once.
const HOUR: usize = 310;
/// Pixels to a millimeter at the wound on a frame 720 high. Kept to these, so a wound that comes out a little
/// wider or narrower after a change is still pictured at the same scale.
const SCALES: [f32; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 24.0];
/// The scale a rim is pictured at, and the frame after the wound the first of those is taken.
const RIM: f32 = 8.0;
const RIMS: usize = 12;

/// How far off and how narrow a view puts `scale` pixels to the millimeter: from half a meter, or further back
/// rather than wider than the view the whole of them is taken with.
fn lens(scale: f32) -> (f32, f32) {
    let high = 0.72 / scale;
    let far = (high / 2.0 / 0.35_f32.tan()).max(0.5);
    (far, 2.0 * (high / 2.0 / far).atan())
}

/// An opening in the skin: where it is and which way it faces on the piece of them it's in and then on the two
/// nearest, since the first may go to pieces, and the scale it's pictured at.
struct Opening {
    on: Vec<(ObjectId, Vec3, Vec3)>,
    scale: f32,
}

impl Opening {
    /// Where to look at it from now, and where it is: straight out of it if that's clear, else the nearest way
    /// round that is, since they may be lying on it or have an arm across it.
    fn view(&self, ctx: &Context, scale: f32) -> Option<(Vec3, Vec3)> {
        let (far, _) = lens(scale);
        let (own, spot, out) = self.on.iter().find_map(|&(part, at, out)| {
            let handle = ctx.objects.get(part)?.body?;
            let body = ctx.world.body(handle)?;
            Some((handle, body.to_world(at), body.rotation * out))
        })?;
        let mut ways: Vec<Vec3> = (0..24)
            .map(|k| {
                let y = (k as f32 + 0.5) / 24.0;
                let around = k as f32 * 2.399_963;
                Vec3::new((1.0 - y * y).sqrt() * around.cos(), y, (1.0 - y * y).sqrt() * around.sin())
            })
            .collect();
        ways.sort_by(|a, b| b.dot(out).total_cmp(&a.dot(out)));
        // anything but the wounded part itself between the eye and it
        let clear = |way: &&Vec3| (spot + **way * far).y > 0.1 && ctx.world.raycast_filtered(spot + **way * far, -**way, far, |body, _| body != own).is_none();
        let way = [out].iter().chain(&ways).find(clear).copied().unwrap_or(Vec3::Y);
        Some((spot + way * far, spot))
    }
}

/// The two widest openings in the skin of the one person there, or where the case says to look if nothing has
/// opened, and how far across each is.
fn openings(ctx: &Context, look: Vec3, from: Vec3) -> Vec<(Opening, f32)> {
    let mut mouths: Vec<_> = wound_mouths(ctx, 0).into_iter().take(2).map(|(spot, out, across, part)| (spot, out, across, Some(part))).collect();
    if mouths.is_empty() {
        mouths.push((look, Vec3::ZERO, 0.12, None));
    }
    let found = |(spot, out, across, part): (Vec3, Vec3, f32, Option<ObjectId>)| {
        // a third of the frame's height
        let wanted = 0.24 / across;
        let scale = SCALES.into_iter().min_by(|a, b| (a / wanted).ln().abs().total_cmp(&(b / wanted).ln().abs())).unwrap_or(1.0);
        let out = if out == Vec3::ZERO { from.normalize() } else { out };
        let on_part = |&id: &ObjectId| {
            let body = ctx.world.body(ctx.objects.get(id)?.body?)?;
            Some((id, body.to_local(spot), body.rotation.inverse() * out))
        };
        let mut on: Vec<_> = ctx.humans[0].parts.iter().filter_map(on_part).collect();
        on.sort_by(|a, b| (Some(b.0) == part).cmp(&(Some(a.0) == part)).then(a.1.length().total_cmp(&b.1.length())));
        on.truncate(3);
        (Opening { on, scale }, across)
    };
    mouths.into_iter().map(found).collect()
}

pub struct Closeups {
    dir: PathBuf,
    case: Case,
    beat: usize,
    openings: Vec<Opening>,
}

impl Closeups {
    /// The case called `name`, or every case's name if there's none.
    pub fn new(dir: PathBuf, name: &str) -> Result<Self, Vec<&'static str>> {
        let case = cases().into_iter().find(|case| case.0 == name).ok_or_else(|| cases().iter().map(|case| case.0).collect::<Vec<_>>())?;
        Ok(Self { dir, case, beat: 0, openings: Vec::new() })
    }

    pub fn update(&mut self, ctx: &mut Context) -> bool {
        let (name, wound, look, from, dressed) = self.case;
        let indoors = indoors(name);
        let yaw = if indoors { ROOM_YAW } else { 0.0 };
        let turn = Quat::from_rotation_y(yaw);
        let (look, from) = (turn * look, turn * from);
        let beat = self.beat;
        self.beat += 1;
        if beat == 0 {
            crate::build_plain(ctx);
            if indoors {
                room(ctx, Vec3::ZERO, turn);
            }
            if name.ends_with("_vinyl") {
                vinyl(ctx, Vec3::ZERO);
            }
            stand(ctx, name, Vec3::ZERO, yaw, dressed);
        }
        if beat == WOUND {
            wound.apply(ctx, Vec3::ZERO, turn, false);
        }
        if beat == WOUND + HOUR {
            ctx.skip_time(3600.0 - HOUR as f32 / 30.0);
        }
        let after = beat.saturating_sub(WOUND);
        // a room's case is about what lands on its wall and floor
        if after == 4 && !indoors {
            for (k, (opening, across)) in openings(ctx, look, from).into_iter().enumerate() {
                println!("{name} m{k}: {:.0} mm across, {} px/mm, the frame {:.0} mm high", across * 1e3, opening.scale, 720.0 / opening.scale);
                self.openings.push(opening);
            }
        }
        // between pictures the view rests on the whole of them, so every close picture gets the exposure the eye
        // would have looking at the person, not one that has brightened to suit the inside of a wound
        ctx.camera.fov_y = 0.7;
        let parts: Vec<Vec3> = ctx.humans.first().map_or(Vec::new(), |h| h.parts.iter().filter_map(|&p| ctx.objects.get(p).and_then(|o| ctx.world.body(o.body?)).map(|b| b.position)).collect());
        if indoors || after < 30 || parts.is_empty() {
            crate::look_at(ctx, look + from, look);
        } else {
            // wherever they've got to: all that's near the pelvis, since what has flown off would draw the view away
            let near: Vec<Vec3> = parts.iter().copied().filter(|p| p.distance(parts[0]) < 1.2).collect();
            let middle = near.iter().sum::<Vec3>() / near.len() as f32;
            crate::look_at(ctx, middle + Vec3::new(0.7, 1.2, 1.6), middle);
        }
        if let (Some((_, when)), Some(person)) = (TAKEN.iter().find(|t| t.0 == after), ctx.humans.first()) {
            println!("{name} {when}: {:.0} mL lost, {:.0} lying about", (person.vitals.full - person.vitals.blood) * 1e3, ctx.gore.spilt() * 1e6);
        }
        let last = TAKEN[TAKEN.len() - 1].0 + self.openings.len();
        if let Some(&(first, when)) = TAKEN.iter().find(|t| (t.0..=t.0 + self.openings.len()).contains(&after)) {
            match self.openings.get(after - first) {
                Some(opening) => {
                    if let Some((eye, spot)) = opening.view(ctx, opening.scale) {
                        crate::look_at(ctx, eye, spot);
                        ctx.camera.fov_y = lens(opening.scale).1;
                        ctx.renderer.screenshot(self.dir.join(format!("{name}_m{}_{when}.bmp", after - first)));
                    }
                }
                None => ctx.renderer.screenshot(self.dir.join(format!("{name}_whole_{when}.bmp"))),
            }
        }
        if let Some(opening) = after.checked_sub(RIMS).and_then(|k| self.openings.get(k)).filter(|opening| opening.scale < RIM) {
            if let Some((eye, spot)) = opening.view(ctx, RIM) {
                crate::look_at(ctx, eye, spot);
                ctx.camera.fov_y = lens(RIM).1;
                ctx.renderer.screenshot(self.dir.join(format!("{name}_m{}_rim.bmp", after - RIMS)));
            }
        }
        after < last
    }
}

pub struct Views {
    pub dir: PathBuf,
    pub frame: usize,
}

impl Views {
    pub fn update(&mut self, ctx: &mut Context) -> bool {
        // up the street past the houses to the park, and the stone cottage with its bay close to
        let views = [
            ("street", Vec3::new(1.2, 2.4, 54.0), Vec3::new(1.0, 1.6, 20.0)),
            ("cottage", Vec3::new(4.6, 2.5, 7.2), Vec3::new(-1.8, 1.35, -4.2)),
        ];
        // two seconds for the town to come to rest, then a few frames on each view before its picture
        let since = self.frame.saturating_sub(60);
        self.frame += 1;
        let Some(&(name, eye, target)) = views.get(since / 4) else { return false };
        crate::look_at(ctx, eye, target);
        if self.frame > 60 && since % 4 == 3 {
            ctx.renderer.screenshot(self.dir.join(format!("town_{name}.bmp")));
        }
        true
    }
}
