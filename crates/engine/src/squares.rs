//! A town that's only there where somebody is. The ground's divided into squares, and what stands in each is worked out by a function
//! any thread can call, the same every time. Within `NEAR` of the eye, and round whatever's moving further off, all of a square's
//! there, solid and breakable; past that it's drawn as one plain mesh and there's nothing in it to touch. They're put together in the
//! workshop, and put in and taken away here a square a frame, so that a town costs what's near whatever its size.
//!
//! What's been broken, bled on or left lying about can't be worked out again from nothing: a square with any of that in it stays.

use crate::ballistics::Substance;
use crate::built::{share_out, Bump, Gives, Kit, Owner};
use crate::context::{Context, Destructible, Object, ObjectId};
use crate::workshop::{later, soon, Later};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use glengine_physics::{Body, BodyKind, Laid};
use glengine_render::{Material, MeshData, MeshId, PackedMesh, Room};
use rayon::prelude::*;
use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

/// A square is all there from this near the eye, m, and gone again past the second: somebody walking along the line between the two
/// would otherwise have it come and go.
const NEAR: f32 = 128.0;
const GOES: f32 = 168.0;
/// Round whatever's moving out of reach of that.
const MOVING: f32 = 24.0;
/// The eye's never this near one that isn't there: the frame waits for it. It's only so after a jump to somewhere else.
const MUST: f32 = 24.0;
/// How many are put together at once, so that where somebody's got to by then goes for the rest.
const IN_HAND: usize = 4;
/// Seconds before one that couldn't go is looked at again.
const STAYS: f32 = 2.0;

/// A square of a town, or any other oblong of ground.
pub struct Square {
    /// The ground it covers, x and z. No two have any of it in common.
    pub low: Vec2,
    pub high: Vec2,
    /// Everything that stands in it, however far that sticks out over others. A building's all in one, since its walls hold each other
    /// up.
    pub near: Arc<dyn Fn() -> Contents + Send + Sync>,
    /// What's drawn of it from `NEAR` and further.
    pub far: Arc<dyn Fn() -> MeshData + Send + Sync>,
}

/// What stands in a square, in the world's space.
#[derive(Default)]
pub struct Contents {
    pub solids: Vec<Fixed>,
    /// What's drawn that's nobody's own, a sign or a door's frame, and in which picture. It goes with the solid it's on.
    pub trim: Vec<(u32, MeshData)>,
    pub panes: Vec<(Body, Destructible)>,
    pub kits: Vec<Stood>,
    /// Lit rooms as they'd be if they stood square, and how far each is turned about its middle (see `Context::turned_rooms`).
    pub rooms: Vec<(Room, f32)>,
}

/// Something solid that breaks.
pub struct Fixed {
    /// Its density's what it weighs.
    pub body: Body,
    pub mesh: MeshData,
    /// Those of one number are drawn together: a storey, or a corner of the square, that's often out of sight when the rest isn't.
    pub picture: u32,
    pub breaks: Destructible,
    pub gives: Gives,
    pub substance: Substance,
    /// See `Context::spawn_road_surface`.
    pub grip: f32,
    pub looseness: f32,
}

/// A piece of furniture there are many of, on the floor at `at` and turned by `turn` about y (see `Context::spawn_kit`).
pub struct Stood {
    pub key: u64,
    pub kit: Arc<Kit>,
    pub at: Vec3,
    pub turn: f32,
    pub solids: Vec<[Vec3; 2]>,
}

/// One of the solids, once it's in `Laid` and a picture.
struct Drawn {
    picture: usize,
    range: Range<usize>,
    breaks: Destructible,
    gives: Gives,
    substance: Substance,
    hold: (f32, f32),
}

/// Everything about a square that can be worked out away from the world. Its bodies are the solids', the panes' and the kits' boxes, one
/// after another.
struct Made {
    laid: Laid,
    solids: Vec<Drawn>,
    pictures: Vec<PackedMesh>,
    panes: Vec<Destructible>,
    kits: Vec<(Stood, Vec<Bump>)>,
    rooms: Vec<(Room, f32)>,
}

/// What there is of a square in the world.
struct Standing {
    piece: usize,
    /// The box round all of it, and how many bodies there had been in the world by the time it was there.
    low: Vec3,
    high: Vec3,
    births: u64,
    /// Everything with a body, and what it was drawn as when it was put there.
    things: Vec<(ObjectId, MeshId)>,
    pictures: Vec<ObjectId>,
    kits: Vec<usize>,
    rooms: Vec<(Room, f32)>,
}

enum Near {
    Away,
    Making(Later<Made>),
    /// On its way to the card.
    Sending(Vec<MeshId>, Later<Made>),
    There(Box<Standing>),
}

struct Place {
    square: Square,
    /// What it reaches over, x and z, with whatever sticks out of it.
    low: Vec2,
    high: Vec2,
    near: Near,
    /// What it's drawn as while it's away, hidden while it isn't.
    far: Option<ObjectId>,
    /// It isn't looked at again for whether it can go till then (`Context::time`).
    stays: f32,
}

impl Place {
    fn away(&self, at: Vec2) -> f32 {
        at.distance(at.clamp(self.low, self.high))
    }
}

/// The squares there are, and how high the ground is where they aren't.
#[derive(Default)]
pub(crate) struct Squares {
    places: Vec<Place>,
    height: Option<Arc<dyn Fn(Vec2) -> f32 + Send + Sync>>,
    /// The rooms of those that are there.
    pub(crate) rooms: Vec<(Room, f32)>,
}

impl Squares {
    /// How high the ground is somewhere there may be none to stand on: the square it's in is away, or the next one, whose paving can
    /// reach over the line between them. People there were taken for falling, and knocked down whoever was near.
    pub(crate) fn level(&self, at: Vec3) -> Option<f32> {
        let at = at.xz();
        let away = self.places.iter().any(|place| at.cmpge(place.low).all() && at.cmple(place.high).all() && !matches!(place.near, Near::There(_)));
        if away { self.height.as_ref().map(|height| height(at)) } else { None }
    }
}

/// Works out all of a square that can be before it's put in the world.
fn put_together(contents: Contents) -> Made {
    let Contents { solids, trim, panes, kits, rooms } = contents;
    let mut which: Vec<u32> = solids.iter().map(|solid| solid.picture).chain(trim.iter().map(|t| t.0)).collect();
    which.sort_unstable();
    which.dedup();
    let picture = |number: u32| which.binary_search(&number).unwrap();
    let mut meshes = vec![MeshData::default(); which.len()];
    let mut bodies = Vec::with_capacity(solids.len() + panes.len());
    let mut owners = Vec::with_capacity(solids.len());
    let mut drawn = Vec::with_capacity(solids.len());
    for Fixed { body, mesh, picture: number, breaks, gives, substance, grip, looseness } in solids {
        let (k, (low, high)) = (picture(number), body.aabb());
        let from = meshes[k].indices.len();
        meshes[k].append(&mesh);
        owners.push(Owner { mesh: k, drawn: from..meshes[k].indices.len(), low, high });
        drawn.push(Drawn { picture: k, range: 0..0, breaks, gives, substance, hold: (grip, looseness) });
        bodies.push(body);
    }
    for (number, mesh) in &trim {
        meshes[picture(*number)].append(mesh);
    }
    let kits: Vec<(Stood, Vec<Bump>)> = kits
        .into_iter()
        .map(|stood| {
            let boxes = stood.kit.boxes(stood.at, Quat::from_rotation_y(stood.turn), &stood.solids);
            (stood, boxes)
        })
        .collect();
    let (glass, panes): (Vec<Body>, Vec<Destructible>) = panes.into_iter().unzip();
    bodies.extend(glass);
    bodies.extend(kits.iter().flat_map(|(_, boxes)| boxes.iter().map(|bump| bump.body.clone())));
    let laid = Laid::new(bodies);
    let (meshes, ranges) = share_out(&meshes, &owners, |low, high, near| laid.query(low, high, |k| near.extend((k < owners.len()).then_some(k))));
    drawn.iter_mut().zip(ranges).for_each(|(drawn, range)| drawn.range = range);
    Made { laid, solids: drawn, pictures: meshes.into_par_iter().map(PackedMesh::new).collect(), panes, kits, rooms }
}

impl Context {
    /// Has the ground be `squares` from now on, with everything near `at` there straight away. `height` is how high it is anywhere, for
    /// whoever's walking about where it isn't.
    pub fn lay_out(&mut self, squares: Vec<Square>, height: impl Fn(Vec2) -> f32 + Send + Sync + 'static, at: Vec3) {
        self.squares.places.extend(squares.into_iter().map(|square| Place { low: square.low, high: square.high, square, near: Near::Away, far: None, stays: 0.0 }));
        self.squares.height = Some(Arc::new(height));
        // all of them are seen from the first, and it's by how they look from far off that it's known how far each reaches
        let far: Vec<usize> = (0..self.squares.places.len()).filter(|&k| self.squares.places[k].far.is_none()).collect();
        let made: Vec<PackedMesh> = far.par_iter().map(|&k| PackedMesh::new((self.squares.places[k].square.far)())).collect();
        for (k, mesh) in far.into_iter().zip(made) {
            let place = &mut self.squares.places[k];
            for v in &mesh.data.vertices {
                let at = Vec3::from(v.position).xz();
                (place.low, place.high) = (place.low.min(at), place.high.max(at));
            }
            let (id, sending) = self.renderer.find_room(std::slice::from_ref(&mesh));
            sending.into_iter().for_each(|sending| sending.send(&mesh));
            self.show_far(k, id[0]);
        }
        self.bring(at, NEAR);
    }

    /// How many squares are all there.
    pub fn squares_there(&self) -> usize {
        self.squares.places.iter().filter(|place| matches!(place.near, Near::There(_))).count()
    }

    /// Has all the squares within `reach` of somewhere be there before anything else happens.
    pub fn bring(&mut self, at: Vec3, reach: f32) {
        let wanted: Vec<usize> = (0..self.squares.places.len()).filter(|&k| self.squares.places[k].away(at.xz()) < reach && !matches!(self.squares.places[k].near, Near::There(_))).collect();
        if wanted.is_empty() {
            return;
        }
        // those that are in hand already are waited for
        let (begun, fresh): (Vec<usize>, Vec<usize>) = wanted.into_iter().partition(|&k| !matches!(self.squares.places[k].near, Near::Away));
        let made: Vec<Made> = fresh.par_iter().map(|&k| put_together((self.squares.places[k].square.near)())).collect();
        for (k, made) in fresh.into_iter().zip(made) {
            let (ids, sending) = self.renderer.find_room(&made.pictures);
            sending.into_iter().zip(&made.pictures).for_each(|(sending, mesh)| sending.send(mesh));
            self.put_in(k, ids, made);
        }
        for k in begun {
            while !matches!(self.squares.places[k].near, Near::There(_)) {
                match &self.squares.places[k].near {
                    Near::Making(made) => drop(made.wait()),
                    Near::Sending(_, made) => drop(made.wait()),
                    _ => return,
                }
                self.carry_on(k);
            }
        }
    }

    fn show_far(&mut self, k: usize, mesh: MeshId) {
        let hidden = matches!(self.squares.places[k].near, Near::There(_));
        let id = self.objects.insert(Object { hidden, transform: Mat4::IDENTITY, ..Object::new(mesh, None, Material::CONCRETE) });
        self.squares.places[k].far = Some(id);
    }

    /// Takes a square that's being put together on a step, if what it's waiting for is done. Says whether it was put in the world.
    fn carry_on(&mut self, k: usize) -> bool {
        match std::mem::replace(&mut self.squares.places[k].near, Near::Away) {
            Near::Making(made) => match made.take() {
                Ok(made) => {
                    let (ids, sending) = self.renderer.find_room(&made.pictures);
                    let sent = soon(move || {
                        sending.into_iter().zip(&made.pictures).for_each(|(sending, mesh)| sending.send(mesh));
                        made
                    });
                    self.squares.places[k].near = Near::Sending(ids, sent);
                }
                Err(made) => self.squares.places[k].near = Near::Making(made),
            },
            Near::Sending(ids, made) => match made.take() {
                Ok(made) => {
                    self.put_in(k, ids, made);
                    return true;
                }
                Err(made) => self.squares.places[k].near = Near::Sending(ids, made),
            },
            near => self.squares.places[k].near = near,
        }
        false
    }

    fn put_in(&mut self, k: usize, meshes: Vec<MeshId>, made: Made) {
        let Made { laid, solids, pictures, panes, kits, rooms } = made;
        let mut ids = Vec::with_capacity(laid.bodies().len());
        for solid in &solids {
            ids.push(self.unseen_object(solid.substance));
        }
        for (body, &glass) in laid.bodies()[solids.len()..].iter().zip(&panes) {
            let mesh = self.mesh_of(body, Material::GLASS);
            ids.push(self.objects.insert(Object { destructible: Some(glass), ..Object::new(mesh, None, Material::GLASS) }));
        }
        for bump in kits.iter().flat_map(|kit| &kit.1) {
            ids.push(self.unseen_object(bump.substance));
        }
        debug_assert_eq!(ids.len(), laid.bodies().len());
        let (low, high) = laid.bodies().iter().map(Body::aabb).fold((Vec3::MAX, Vec3::MIN), |(low, high), b| (low.min(b.0), high.max(b.1)));
        let tags: Vec<u64> = ids.iter().map(|id| id.to_bits()).collect();
        let (piece, bodies) = self.world.lay(laid, &tags);
        let things: Vec<(ObjectId, MeshId)> = ids
            .iter()
            .zip(bodies)
            .map(|(&id, body)| {
                let object = self.objects.get_mut(id).unwrap();
                object.body = Some(body);
                (id, object.mesh)
            })
            .collect();
        let pictures: Vec<ObjectId> = meshes.into_iter().zip(pictures).map(|(id, mesh)| self.hang_picture(id, mesh.data)).collect();
        for (&id, solid) in ids.iter().zip(solids) {
            self.objects.get_mut(id).unwrap().tire_surface = Some(solid.hold);
            self.draw_in(id, Some(pictures[solid.picture]), solid.range, solid.breaks, solid.gives);
        }
        let mut boxes = ids[ids.len() - kits.iter().map(|kit| kit.1.len()).sum::<usize>()..].iter().copied();
        let kits = kits
            .into_iter()
            .map(|(stood, bumps)| {
                let solids = boxes.by_ref().take(bumps.len()).collect();
                self.stand_kit(stood.key, &stood.kit, stood.at, Quat::from_rotation_y(stood.turn), &bumps, solids)
            })
            .collect();
        // as far as what lies against it or on top of it
        let (low, high) = (low - 0.5, high + 1.5);
        let place = &mut self.squares.places[k];
        (place.low, place.high) = (place.low.min(low.xz()), place.high.max(high.xz()));
        place.near = Near::There(Box::new(Standing { piece, low, high, births: self.world.births(), things, pictures, kits, rooms }));
        if let Some(far) = place.far.and_then(|far| self.objects.get_mut(far)) {
            far.hidden = true;
        }
        self.light_squares();
    }

    fn light_squares(&mut self) {
        let there = self.squares.places.iter().filter_map(|place| if let Near::There(standing) = &place.near { Some(&standing.rooms) } else { None });
        self.squares.rooms = there.flatten().copied().collect();
    }

    /// Whether everything in a square's as it was put there, with nothing else lying about in it.
    fn is_as_it_was(&self, k: usize) -> bool {
        let Near::There(standing) = &self.squares.places[k].near else { return false };
        let whole = |&(id, mesh): &(ObjectId, MeshId)| {
            self.objects.get(id).is_some_and(|o| o.mesh == mesh && o.worn == 0.0 && o.cracked.is_none() && o.dent.is_none() && o.body.is_some_and(|body| self.world.is_laid(body)))
        };
        let (low, high) = (standing.low, standing.high);
        // anything that moves, and what's been fixed there since
        let mut litter = false;
        self.world.query_aabb(low, high, |body| {
            litter |= !self.world.is_laid(body) && self.world.body(body).is_some_and(|b| b.is_dynamic() || b.kind == BodyKind::Static && self.world.born_since(body, standing.births));
        });
        litter |= self.gobbets.lie_in(low, high) || self.rubble.lies_in(low, high) || self.gore.lies_in(low, high);
        !litter && standing.things.iter().all(whole) && standing.kits.iter().all(|&kit| self.is_whole(kit))
    }

    fn take_away(&mut self, k: usize) {
        let Near::There(standing) = std::mem::replace(&mut self.squares.places[k].near, Near::Away) else { return };
        let Standing { piece, things, pictures, kits, .. } = *standing;
        self.world.take_up(piece);
        for (id, _) in things {
            if let Some(object) = self.objects.remove(id) {
                self.renderer.remove_mesh(object.mesh);
            }
        }
        kits.into_iter().for_each(|kit| self.drop_kit(kit));
        let gone: Vec<Option<MeshData>> = pictures.into_iter().map(|picture| self.drop_picture(picture)).collect();
        // a few megabytes, which take a while to give back
        later(false, move || drop(gone));
        if let Some(far) = self.squares.places[k].far.and_then(|far| self.objects.get_mut(far)) {
            far.hidden = false;
        }
        self.light_squares();
    }
}

/// Lets go of all of it, for a world that's being started again.
pub(crate) fn forget(ctx: &mut Context) {
    for k in 0..ctx.squares.places.len() {
        ctx.take_away(k);
        if let Near::Sending(meshes, sent) = std::mem::replace(&mut ctx.squares.places[k].near, Near::Away) {
            // its room mustn't be anybody else's while it's still on its way there
            sent.wait();
            meshes.into_iter().for_each(|mesh| ctx.renderer.remove_mesh(mesh));
        }
        if let Some(far) = ctx.squares.places[k].far {
            ctx.despawn(far);
        }
    }
    ctx.squares = Squares::default();
}

/// Has the squares there should be come and go. One's put in or taken away a frame at the most.
pub(crate) fn tend(ctx: &mut Context) {
    if ctx.squares.places.is_empty() {
        return;
    }
    let began = Instant::now();
    let eye = ctx.camera.position.xz();
    ctx.bring(ctx.camera.position, if ctx.can_wait() { MUST } else { NEAR });
    // whatever's still going past where everything is takes some of the ground with it
    let moving: Vec<Vec2> = ctx.world.awake().iter().filter_map(|&body| ctx.world.body(body)).filter(|b| b.is_dynamic()).map(|b| b.position.xz()).filter(|at| at.distance(eye) > NEAR - MOVING).collect();
    let time = ctx.time;
    let mut wanted: Vec<(f32, usize)> = Vec::new();
    let mut goes = None;
    let mut in_hand = Vec::new();
    for (k, place) in ctx.squares.places.iter().enumerate() {
        let away = place.away(eye);
        let near = away < NEAR || (!moving.is_empty() && moving.iter().any(|&at| place.away(at) < MOVING));
        match place.near {
            Near::Away if near => wanted.push((away, k)),
            Near::There(_) if !near && away > GOES && place.stays <= time => goes = goes.or(Some(k)),
            Near::Making(_) | Near::Sending(..) => in_hand.push(k),
            _ => {}
        }
    }
    let put = in_hand.iter().any(|&k| ctx.carry_on(k));
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, k) in wanted.into_iter().take(IN_HAND.saturating_sub(in_hand.len())) {
        let near = ctx.squares.places[k].square.near.clone();
        ctx.squares.places[k].near = Near::Making(later(true, move || put_together(near())));
    }
    if let Some(k) = goes.filter(|_| !put) {
        if ctx.is_as_it_was(k) {
            ctx.take_away(k);
        } else {
            ctx.squares.places[k].stays = time + STAYS;
        }
    }
    ctx.timings.squares += began.elapsed().as_secs_f32();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::tests::with_test_context;
    use crate::context::Destructible;
    use crate::meshing::hull_mesh_with;
    use glengine_physics::{Hull, Shape};

    /// A wall on a slab of ground, with a pane beside it and a crate that's a kit.
    fn street() -> Contents {
        let block = |half: Vec3, at: Vec3, material: Material, gives: Gives| {
            let mut mesh = hull_mesh_with(&Hull::cuboid(half), |_| material);
            mesh.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) + at).to_array());
            let breaks = Destructible { toughness: 200.0, ..Destructible::brick() };
            Fixed { body: Body::new_static(Shape::cuboid(half)).with_position(at).with_density(1900.0), mesh, picture: 0, breaks, gives, substance: Substance::Brick, grip: 1.0, looseness: 0.0 }
        };
        let mut crate_box = Kit { mesh: hull_mesh_with(&Hull::cuboid(Vec3::splat(0.5)), |_| Material::WOOD), parts: Vec::new() };
        crate_box.part(Vec3::splat(-0.5), Vec3::splat(0.5), Destructible::brick(), Gives::Through, Substance::Wood, 600.0);
        Contents {
            solids: vec![block(Vec3::new(20.0, 0.5, 20.0), Vec3::new(20.0, -0.5, 20.0), Material::CONCRETE, Gives::Dug), block(Vec3::new(2.0, 1.5, 0.15), Vec3::new(20.0, 1.5, 20.0), Material::BRICK, Gives::Through)],
            trim: Vec::new(),
            panes: vec![(Body::new_static(Shape::cuboid(Vec3::new(0.5, 1.0, 0.005))).with_position(Vec3::new(22.5, 1.0, 20.0)).with_density(2500.0), Destructible::glass())],
            kits: vec![Stood { key: 0x5C0A_7E57, kit: Arc::new(crate_box), at: Vec3::new(10.0, 0.5, 10.0), turn: 0.4, solids: vec![[Vec3::splat(-0.5), Vec3::splat(0.5)]] }],
            rooms: Vec::new(),
        }
    }

    fn laid_out(ctx: &mut Context) {
        ctx.clear();
        let square = Square { low: Vec2::ZERO, high: Vec2::splat(40.0), near: Arc::new(street), far: Arc::new(|| MeshData::sphere(3.0, 8, 6, Material::BRICK)) };
        ctx.lay_out(vec![square], |_| 7.0, Vec3::new(20.0, 2.0, 60.0));
    }

    fn look_from(ctx: &mut Context, away: f32) {
        ctx.camera.position = Vec3::new(20.0, 2.0, 40.0 + away);
        tend(ctx);
    }

    fn there(ctx: &Context) -> bool {
        matches!(ctx.squares.places[0].near, Near::There(_))
    }

    #[test]
    fn a_square_goes_once_its_far_off_and_is_the_same_when_its_back() {
        with_test_context(|ctx| {
            laid_out(ctx);
            assert!(there(ctx) && ctx.squares.level(Vec3::new(20.0, 0.0, 20.0)).is_none());
            let bodies = ctx.world.body_count();
            assert_eq!(bodies, 4);
            let far = ctx.squares.places[0].far.unwrap();
            for _ in 0..3 {
                look_from(ctx, GOES - 2.0);
                assert!(there(ctx), "it went while it was near enough");
                look_from(ctx, GOES + 2.0);
                assert!(!there(ctx));
                assert_eq!((ctx.world.body_count(), ctx.objects.iter().count()), (0, 1), "something of it was left");
                assert!(!ctx.objects.get(far).unwrap().hidden, "nothing's drawn there");
                assert_eq!(ctx.squares.level(Vec3::new(20.0, 0.0, 20.0)), Some(7.0));
                look_from(ctx, NEAR + 2.0);
                assert!(!there(ctx), "it came back too soon");
                look_from(ctx, NEAR - 2.0);
                assert!(there(ctx) && ctx.objects.get(far).unwrap().hidden);
                assert_eq!(ctx.world.body_count(), bodies);
            }
            let wall = ctx.world.raycast(Vec3::new(20.0, 1.5, 25.0), Vec3::NEG_Z, 9.0).and_then(|hit| ctx.object_of(hit.body)).unwrap();
            assert!(ctx.damage(wall, Vec3::new(20.0, 1.5, 20.15), Vec3::NEG_Z, 1500.0), "it doesn't break any more");
        });
    }

    #[test]
    fn what_was_broken_or_has_something_lying_in_it_stays() {
        with_test_context(|ctx| {
            laid_out(ctx);
            let ball = ctx.spawn(Body::new_dynamic(Shape::sphere(0.2), 500.0).with_position(Vec3::new(5.0, 0.2, 5.0)), Material::STEEL);
            look_from(ctx, 400.0);
            assert!(there(ctx), "the ground went from under a ball");
            ctx.despawn(ball);
            ctx.time += STAYS + 1.0;
            look_from(ctx, 400.0);
            assert!(!there(ctx));

            look_from(ctx, 10.0);
            let wall = ctx.world.raycast(Vec3::new(20.0, 1.5, 25.0), Vec3::NEG_Z, 9.0).and_then(|hit| ctx.object_of(hit.body)).unwrap();
            ctx.damage(wall, Vec3::new(20.0, 1.5, 20.15), Vec3::NEG_Z, 1500.0);
            let left: Vec<ObjectId> = ctx.objects.iter().map(|(id, _)| id).collect();
            look_from(ctx, 400.0);
            assert!(there(ctx) && left.iter().all(|&id| ctx.objects.get(id).is_some()), "a broken wall was forgotten");
        });
    }

    #[test]
    fn what_was_spilled_stuck_or_left_on_the_part_that_sticks_out_keeps_it_there_too() {
        with_test_context(|ctx| {
            let gone = |ctx: &mut Context| {
                ctx.time += STAYS + 1.0;
                look_from(ctx, 600.0);
                !there(ctx)
            };
            // the slab goes on 60 m past the square
            let sticks_out = || {
                let mut contents = street();
                let half = Vec3::new(30.0, 0.5, 5.0);
                let at = Vec3::new(70.0, -0.5, 20.0);
                let mut mesh = hull_mesh_with(&Hull::cuboid(half), |_| Material::CONCRETE);
                mesh.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) + at).to_array());
                contents.solids.push(Fixed { body: Body::new_static(Shape::cuboid(half)).with_position(at), mesh, picture: 0, breaks: Destructible::brick(), gives: Gives::Dug, substance: Substance::Concrete, grip: 1.0, looseness: 0.0 });
                contents
            };
            ctx.clear();
            ctx.lay_out(vec![Square { low: Vec2::ZERO, high: Vec2::splat(40.0), near: Arc::new(sticks_out), far: Arc::new(MeshData::default) }], |_| 0.0, Vec3::new(20.0, 2.0, 60.0));
            assert!(gone(ctx));
            // near what sticks out and far from the square: it was there once, so it's known how far it goes
            ctx.camera.position = Vec3::new(100.0 + NEAR - 5.0, 2.0, 20.0);
            tend(ctx);
            assert!(there(ctx), "the end of it isn't there from {} m off", NEAR - 5.0);

            let ball = ctx.spawn(Body::new_dynamic(Shape::sphere(0.2), 500.0).with_position(Vec3::new(95.0, 0.2, 20.0)), Material::STEEL);
            assert!(!gone(ctx), "the ground went from under what lay on the end of it");
            ctx.despawn(ball);
            assert!(gone(ctx));

            look_from(ctx, 10.0);
            let frozen = ctx.spawn(Body::new_static(Shape::cuboid(Vec3::splat(0.3))).with_position(Vec3::new(5.0, 0.3, 5.0)), Material::WOOD);
            assert!(!gone(ctx), "what had been fixed there since was left in the air");
            ctx.despawn(frozen);
            assert!(gone(ctx));

            look_from(ctx, 10.0);
            ctx.gore.spray(Vec3::new(20.0, 1.0, 5.0), Vec3::NEG_Y, 60, 1.0, 0.1);
            for _ in 0..90 {
                ctx.step_physics_frame(1.0 / 60.0, true);
                ctx.gore.update(&ctx.world, &ctx.objects, 1.0 / 60.0);
            }
            assert!(!gone(ctx), "the ground went from under wet blood");
            ctx.gore.clear();
            assert!(gone(ctx));
        });
    }

    #[test]
    fn a_square_too_big_for_the_room_there_is_still_comes() {
        with_test_context(|ctx| {
            ctx.clear();
            // more corners each than there's room made for the lot of them in a test's world
            let big = || {
                let ball = MeshData::sphere(5.0, 400, 300, Material::BRICK);
                let mut contents = street();
                contents.trim = (0..12).map(|k| (k, ball.clone())).collect();
                contents.solids.clear();
                contents
            };
            ctx.lay_out(vec![Square { low: Vec2::ZERO, high: Vec2::splat(40.0), near: Arc::new(big), far: Arc::new(MeshData::default) }], |_| 0.0, Vec3::new(20.0, 2.0, 60.0));
            assert!(there(ctx));
        });
    }

    #[test]
    fn whoever_walks_where_the_ground_is_away_keeps_to_its_height_and_nobody_indoors_does() {
        with_test_context(|ctx| {
            laid_out(ctx);
            look_from(ctx, 400.0);
            assert!(!there(ctx));
            let person = || crate::human::Person::new(crate::Build::FIT_MAN, 1.75, 3);
            // the ground would be at 7 m; there's a floor that's always there at 3 under one of them
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(3.0, 0.1, 3.0))).with_position(Vec3::new(30.0, 2.9, 30.0)), Material::CONCRETE);
            let [out, inside] = [Vec3::new(5.0, 7.0, 5.0), Vec3::new(30.0, 3.0, 30.0)].map(|at| ctx.spawn_puppet(person(), at, 0.0));
            for _ in 0..60 {
                crate::puppet::step(ctx, 1.0 / 60.0);
            }
            for (id, height) in [(out, 7.0), (inside, 3.0)] {
                let at = ctx.puppet(id).expect("they fell, and were woken").at().y;
                assert!((at - height).abs() < 0.01, "at {at}, not {height}");
            }
        });
    }

    #[test]
    fn a_square_comes_in_beside_the_game_and_the_ground_underfoot_is_waited_for() {
        with_test_context(|ctx| {
            laid_out(ctx);
            look_from(ctx, 400.0);
            assert!(!there(ctx));
            let steps = std::mem::replace(&mut ctx.fixed_steps, 0);
            let play = std::mem::replace(&mut ctx.in_play, true);
            look_from(ctx, 100.0);
            assert!(!there(ctx), "a frame waited for one that wasn't near");
            for _ in 0..500 {
                std::thread::sleep(std::time::Duration::from_millis(4));
                look_from(ctx, 100.0);
                if there(ctx) {
                    break;
                }
            }
            assert!(there(ctx), "it never came");
            look_from(ctx, 400.0);
            assert!(!there(ctx));
            look_from(ctx, 0.0);
            assert!(there(ctx), "they'd have fallen through where they landed");
            (ctx.fixed_steps, ctx.in_play) = (steps, play);
        });
    }

    #[test]
    fn theres_ground_to_go_by_where_the_next_squares_paving_reaches_over() {
        let square = |low: Vec2| Square { low, high: low + 64.0, near: Arc::new(Contents::default), far: Arc::new(MeshData::default) };
        let there = Near::There(Box::new(Standing { piece: 0, low: Vec3::ZERO, high: Vec3::ZERO, births: 0, things: Vec::new(), pictures: Vec::new(), kits: Vec::new(), rooms: Vec::new() }));
        let (a, b) = (Vec2::ZERO, Vec2::new(64.0, 0.0));
        let places = vec![
            Place { square: square(a), low: a, high: a + 64.0, near: there, far: None, stays: 0.0 },
            // its paving comes three metres over the line
            Place { square: square(b), low: b - 3.0, high: b + 64.0, near: Near::Away, far: None, stays: 0.0 },
        ];
        let squares = Squares { places, height: Some(Arc::new(|_| 1.5)), rooms: Vec::new() };
        assert_eq!(squares.level(Vec3::new(62.0, 0.0, 30.0)), Some(1.5));
        assert_eq!(squares.level(Vec3::new(40.0, 0.0, 30.0)), None);
        assert_eq!(squares.level(Vec3::new(90.0, 0.0, 30.0)), Some(1.5));
    }
}
