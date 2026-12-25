//! Opening somebody up while the game goes on. What a wound does to a body (which cells go, what comes away, what bleeds) is
//! worked out there and then in `carve`. The rest takes most of a tenth of a second on every core: cutting the skin and the
//! clothes, making the wound's walls, and making all of what's drawn again. In play that's done beside the game, on a copy of
//! the body that shares what it doesn't change, and the body's drawn as it was for the two or three frames it takes. Whatever
//! lands on the skin meanwhile waits, and lands on the new one.
//!
//! In a run that has to come out the same every time, and in tests, all of it's done at once.

use crate::context::Context;
use crate::drape::{Drape, Tied};
use crate::flesh::{Flesh, Shown};
use crate::workshop::{later, soon, Later};
use glam::Mat4;
use glengine_render::{self as render, MadeMesh, MeshData, MeshMaker};
use rayon::prelude::*;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Change = Box<dyn FnOnce(&mut Flesh) + Send + Sync>;

/// Blocks of wound walls made in one go. A blast's come to thousands, and are better seen some at a time.
const MOST_WALLS: usize = 1200;

/// How long a frame may spend on what's landed on people while they were being opened.
const MARKING: Duration = Duration::from_millis(1);

#[derive(Default)]
pub(crate) struct Opening {
    /// Whether wounds are left to be opened beside the game.
    pub(crate) beside: bool,
    /// What's to be done to the shape of their skin the next time it's opened, in order.
    changes: Vec<Change>,
    /// What's landed on it since it was last given over to be opened, in order.
    marks: VecDeque<Change>,
    going_on: Option<Later<Opened>>,
    /// Where the bones of what's drawn of them last were.
    bones: Vec<Mat4>,
}

/// Somebody opened: the body it was done to, and what's drawn of it.
struct Opened {
    body: Flesh,
    tied: Vec<Option<Tied>>,
    skin: MadeMesh,
    vertices: Vec<render::Vertex>,
    shown: Shown,
    walls: Option<MadeMesh>,
    joined: Vec<(usize, usize)>,
}

impl Flesh {
    /// Changes the shape of their skin or clothes, or which piece some of it goes with: now, or when they're next opened.
    pub(crate) fn reshape(&mut self, change: impl FnOnce(&mut Flesh) + Send + Sync + 'static) {
        if self.opening.beside {
            self.opening.changes.push(Box::new(change));
        } else {
            change(self);
        }
    }

    /// Changes how some of their skin or clothes look, once whoever's opening them is done with it.
    pub(crate) fn mark(&mut self, change: impl FnOnce(&mut Flesh) + Send + Sync + 'static) {
        if self.opening.going_on.is_some() || !self.opening.marks.is_empty() {
            self.opening.marks.push_back(Box::new(change));
        } else {
            change(self);
        }
    }

    /// Whether anything's waiting for them to be opened.
    fn wants_opening(&self) -> bool {
        self.changed || self.walls_changed || !self.opening.changes.is_empty() || !self.wall_blocks.is_empty() || !self.wall_regions.is_empty()
    }

    /// Starts on whatever's been done to them, unless somebody's at it already. `anyway` if what's drawn has to be made again
    /// though nothing has.
    pub(crate) fn begin_opening(&mut self, joined: Vec<(usize, usize)>, anyway: bool, maker: MeshMaker) {
        if self.opening.going_on.is_some() || !anyway && !self.wants_opening() {
            return;
        }
        let marks = std::mem::take(&mut self.opening.marks);
        let changes = std::mem::take(&mut self.opening.changes);
        let mut body = self.copy_to_open();
        (self.changed, self.walls_changed, self.stained) = (false, false, false);
        self.opening.going_on = Some(soon(move || {
            marks.into_iter().chain(changes).for_each(|change| change(&mut body));
            body.rebuild_walls(MOST_WALLS);
            // so that blood landing finds whatever's new of them at once
            Arc::make_mut(&mut body.stains).index(&body.vertices);
            body.clothes.par_iter_mut().for_each(|worn| Arc::make_mut(&mut worn.stains).index(&worn.vertices));
            let group = body.groups(&joined);
            let ((skin, vertices, shown), (walls, tied)) = rayon::join(
                || {
                    let (mesh, shown) = body.mesh_shown(&joined);
                    (maker.make(&mesh), mesh.vertices, shown)
                },
                || {
                    let walls = body.walls_mesh(&joined);
                    let tied = body.clothes.par_iter().map(|worn| worn.tied(&group, body.scale)).collect();
                    ((!walls.indices.is_empty()).then(|| maker.make(&walls)), tied)
                },
            );
            Opened { body, tied, skin, vertices, shown, walls, joined }
        }));
    }

    /// Where the bones of what's drawn of them are, given where their pieces' are now: it was made when they were in `then`
    /// pieces, with the bones of the eyes and fingers after those. One that's gone since stays where it was till it's made again.
    pub(crate) fn drawn_bones(&mut self, bones: &[Mat4], then: usize) -> Vec<Mat4> {
        let now = self.pieces.len();
        let mut drawn: Vec<Mat4> = bones[..then.min(now)].iter().chain(&bones[now..]).copied().collect();
        if self.opening.bones.len() == drawn.len() {
            for (bone, was) in drawn.iter_mut().zip(&self.opening.bones).take(then) {
                if *bone == Mat4::ZERO {
                    *bone = *was;
                }
            }
        }
        self.opening.bones.clone_from(&drawn);
        drawn
    }

    /// Whether somebody's at it, or about to be.
    pub(crate) fn is_being_opened(&self) -> bool {
        self.opening.going_on.is_some() || self.wants_opening()
    }

    /// As much of them as opening them takes.
    fn copy_to_open(&mut self) -> Flesh {
        let mut body = self.shared();
        body.wall_blocks = std::mem::take(&mut self.wall_blocks);
        body.wall_regions = std::mem::take(&mut self.wall_regions);
        body
    }

    /// As much of them as it takes to make what's drawn of them, sharing all there's a lot of.
    pub(crate) fn shared(&self) -> Flesh {
        let mut body = Flesh::bare(self.template.clone(), self.mesh, self.walls_object, self.scale, self.pieces.clone(), self.looks);
        body.vertices = self.vertices.clone();
        body.triangles = self.triangles.clone();
        body.stains = self.stains.clone();
        body.covered = self.covered.clone();
        body.skin_bins = self.skin_bins.clone();
        body.indexed = self.indexed.clone();
        body.face = self.face.clone();
        body.walls = self.walls.clone();
        body.carves = self.carves.clone();
        body.carves_in_seg = self.carves_in_seg.clone();
        body.breaks = self.breaks.clone();
        body.held = self.held.clone();
        body.clothes = self.clothes.iter().map(Drape::beside).collect();
        body.has_blood = self.has_blood;
        body.has_bruises = self.has_bruises;
        body.has_burns = self.has_burns;
        body
    }

    /// Goes on as the body that was opened.
    fn go_on_as(&mut self, body: Flesh, tied: Vec<Option<Tied>>) {
        let old = (std::mem::replace(&mut self.vertices, body.vertices), std::mem::replace(&mut self.triangles, body.triangles), std::mem::replace(&mut self.walls, body.walls));
        // millions of bytes of them, slow to throw away
        drop(later(false, move || drop(old)));
        (self.stains, self.skin_bins, self.indexed, self.breaks) = (body.stains, body.skin_bins, body.indexed, body.breaks);
        self.has_blood |= body.has_blood;
        self.has_bruises |= body.has_bruises;
        self.has_burns |= body.has_burns;
        self.stained |= body.stained;
        for (block, redraw) in body.wall_blocks {
            *self.wall_blocks.entry(block).or_default() |= redraw;
        }
        // unless they've changed clothes since
        if self.clothes.iter().map(|w| w.object).eq(body.clothes.iter().map(|w| w.object)) {
            for ((worn, opened), tied) in self.clothes.iter_mut().zip(body.clothes).zip(tied) {
                worn.go_on_as(opened, tied);
            }
        }
    }
}

/// Puts on show everyone who's been opened since the last frame. Which people they are.
pub(crate) fn finish(ctx: &mut Context) -> Vec<usize> {
    let mut finished = Vec::new();
    for h in 0..ctx.humans.len() {
        let flesh = &mut ctx.humans[h].flesh;
        let Some(going_on) = flesh.opening.going_on.take() else { continue };
        let opened = match going_on.take() {
            Ok(opened) => opened,
            Err(going_on) => {
                flesh.opening.going_on = Some(going_on);
                continue;
            }
        };
        let Opened { body, tied, skin, vertices, shown, walls, joined } = opened;
        let pieces = body.pieces.len();
        flesh.opening.bones.clear();
        flesh.go_on_as(body, tied);
        flesh.keep_shown(shown, vertices);
        let (mesh, walls_object) = (flesh.mesh, flesh.walls_object);
        if let Some(object) = ctx.objects.get(mesh) {
            ctx.renderer.replace_mesh(object.mesh, skin);
        }
        if let Some(object) = ctx.objects.get(walls_object) {
            match walls {
                Some(walls) => ctx.renderer.replace_mesh(object.mesh, walls),
                None => ctx.renderer.update_mesh(object.mesh, &MeshData::default()),
            }
        }
        ctx.skin_drawn(mesh, pieces, joined);
        finished.push(h);
    }
    // What landed on them meanwhile: thousands of drops, for somebody shot close to. They show a few times a second at most,
    // so what there's no time for now can wait.
    let begun = Instant::now();
    for flesh in ctx.humans.iter_mut().map(|h| &mut h.flesh).filter(|f| f.opening.going_on.is_none()) {
        while begun.elapsed() < MARKING {
            let Some(change) = flesh.opening.marks.pop_front() else { break };
            change(flesh);
        }
    }
    finished
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::cloth::{SHIRT, TROUSERS};
    use crate::context::tests::with_test_context;
    use crate::{spawn_person, Build, Person};
    use glam::Vec3;

    #[test]
    fn someone_opened_beside_the_game_is_as_if_it_had_waited() {
        with_test_context(|ctx| {
            let mut opened = |beside: bool| {
                ctx.clear();
                ctx.repeat(5, 1);
                let h = spawn_person(ctx, Vec3::ZERO, 0.0, &Person { clothes: vec![TROUSERS, SHIRT], ..Person::new(Build::MAN, 1.8, 9) });
                ctx.humans[h].flesh.opening.beside = beside;
                let joined = crate::human::whole_joints();
                for height in [1.0, 1.25] {
                    let sweep = |z: f32| [Vec3::new(-0.3, height, z), Vec3::new(0.3, height + 0.03, z)];
                    ctx.strike(sweep(0.4), sweep(0.05), 60.0, None);
                }
                if beside {
                    let before = ctx.humans[h].flesh.triangles.clone();
                    let maker = ctx.renderer.maker();
                    let flesh = &mut ctx.humans[h].flesh;
                    assert!(flesh.wants_opening());
                    flesh.begin_opening(joined, false, maker);
                    assert_eq!(flesh.triangles, before, "what's drawn meanwhile isn't how they were");
                    flesh.bruise(0, Vec3::new(0.0, 1.0, 0.1), 1.0);
                    assert!(!flesh.has_bruises, "something landed on skin that's about to be replaced");
                    flesh.opening.going_on.as_ref().expect("somebody at it").wait();
                    // whoever made them lets go of them a moment after they're there to be had
                    let finished = std::iter::repeat_with(|| finish(ctx)).inspect(|_| std::thread::sleep(std::time::Duration::from_millis(1))).take(1000).find(|f| !f.is_empty());
                    assert_eq!(finished, Some(vec![h]));
                    assert!(ctx.humans[h].flesh.has_bruises, "what landed meanwhile is lost");
                } else {
                    ctx.humans[h].flesh.rebuild_walls(usize::MAX);
                }
                let flesh = &ctx.humans[h].flesh;
                let at = |vertices: &[crate::flesh::Vertex]| vertices.iter().map(|v| (v.rest, v.piece)).collect::<Vec<_>>();
                let walls: usize = flesh.walls.values().map(|w| w.triangles.len()).sum();
                (at(&flesh.vertices), flesh.triangles.clone(), flesh.clothes.iter().map(|w| (at(&w.vertices), w.triangles.clone())).collect::<Vec<_>>(), walls)
            };
            let (waited, beside) = (opened(false), opened(true));
            assert!(waited.3 > 0, "the cuts opened nothing");
            assert!(waited == beside, "opened beside the game, they've come out some other way");
        });
    }
}
