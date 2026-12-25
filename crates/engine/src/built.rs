//! What a building's made of, and what's fixed in it: thousands of fixed blocks, drawn merged, a picture of many of them at a time,
//! since drawing them one by one would cost more than everything else. A blow that's more than one can take knocks a hole in it
//! round where it landed. What came out is loose, and breaks like anything else; what's left still stands and can be broken again,
//! for as long as something under it or beside it holds it up. Sheet metal's dented and torn instead.
//!
//! A counter or a till is a kit: many blocks that are drawn as one thing, and are one or two plain boxes to bump into, until a blow
//! comes that one of them can't take.

use crate::ballistics::Substance;
use crate::context::{Break, Context, Destructible, Failure, Grain, Object, ObjectId};
use crate::meshing::{hull_mesh_with, DentMesh};
use crate::parting::{extract, part, print_on, seen_at, shift, Piece};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use glengine_physics::{scatter_sites, voronoi, Body, BodyHandle, BodyKind, Chunk, Face, HashMap, HashSet, Hull, Rng, Shape};
use glengine_render::{Material, MeshData, MeshId, Surface, Vertex};
use rayon::prelude::*;
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A block of a building.
#[derive(Clone)]
pub(crate) struct Built {
    look: Look,
    /// A lump left stuck to the edge of a hole. It clings to what's beside it, and holds nothing up itself.
    lump: bool,
    gives: Gives,
    /// kg/m³
    density: f32,
    /// Which way its own axes lie, if it's been given the world's to be drawn by.
    turn: Quat,
    /// The bay it's a board of, and which shelf that is (see `racks`): what stands on it goes with it.
    pub(crate) shelf: Option<(u32, i32)>,
}

/// What becomes of something fixed when a blow comes that it can't take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    /// There's a hole in it.
    Through,
    /// All of it comes away, as a lamp post or a coat on a rail does.
    Whole,
    /// It's the ground: dug into, never through, and nothing has to hold it up.
    Dug,
}

/// How a block's drawn.
#[derive(Clone)]
enum Look {
    /// As these indices of a picture, which is in the world's space.
    Part(ObjectId, Range<usize>),
    /// By itself, as this, in its own space.
    Own(Arc<MeshData>),
    /// With the rest of a kit.
    Kit(usize),
}

/// Something solid of a building that's being put up (see `Context::raise`).
#[derive(Clone)]
pub struct Solid {
    /// What's to be bumped into, which isn't drawn itself.
    pub id: ObjectId,
    /// Which of the building's meshes it's drawn in, and as which of that's indices. What it isn't drawn in is found for it.
    pub mesh: usize,
    pub drawn: Range<usize>,
    pub breaks: Destructible,
    pub gives: Gives,
}

/// One of the boxes a kit's made of, in the kit's own space, and which of its mesh's indices draw it.
#[derive(Clone)]
pub struct Part {
    pub low: Vec3,
    pub high: Vec3,
    pub drawn: Range<usize>,
    pub breaks: Destructible,
    pub gives: Gives,
    pub substance: Substance,
    /// kg/m³
    pub density: f32,
}

/// Something fixed that's made of many parts.
#[derive(Clone, Default)]
pub struct Kit {
    pub mesh: MeshData,
    pub parts: Vec<Part>,
}

impl Kit {
    /// Makes everything drawn since the last part, or the start, part of it: a box from `low` to `high` to hit and be held up by.
    pub fn part(&mut self, low: Vec3, high: Vec3, breaks: Destructible, gives: Gives, substance: Substance, density: f32) {
        let from = self.parts.last().map_or(0, |part| part.drawn.end);
        self.parts.push(Part { low, high, drawn: from..self.mesh.indices.len(), breaks, gives, substance, density });
    }
}

/// One of the few plain boxes there are to bump into of a kit, where it stands.
pub(crate) struct Bump {
    pub(crate) body: Body,
    pub(crate) breaks: Destructible,
    pub(crate) substance: Substance,
}

impl Kit {
    /// Those between the corners in `solids`, low and high, in its own space, with the kit at `at` turned by `turn`.
    pub(crate) fn boxes(&self, at: Vec3, turn: Quat, solids: &[[Vec3; 2]]) -> Vec<Bump> {
        let bump = |&[low, high]: &[Vec3; 2]| {
            let middle = (low + high) * 0.5;
            // it's as strong as the weakest thing in it that could be what's hit
            let inside = |part: &&Part| part.low.cmplt(high + 0.05).all() && part.high.cmpgt(low - 0.05).all();
            let weakest = self.parts.iter().filter(inside).min_by(|a, b| a.breaks.toughness.total_cmp(&b.breaks.toughness))?;
            let most = self.parts.iter().filter(inside).max_by(|a, b| (a.high - a.low).element_product().total_cmp(&(b.high - b.low).element_product()));
            let body = Body::new_static(Shape::cuboid((high - low) * 0.5)).with_position(at + turn * middle).with_rotation(turn);
            Some(Bump { body, breaks: weakest.breaks, substance: most.unwrap_or(weakest).substance })
        };
        solids.iter().filter_map(bump).collect()
    }
}

/// A kit nobody's broken yet.
struct Placed {
    kit: Arc<Kit>,
    at: Vec3,
    turn: Quat,
    drawn: ObjectId,
    solids: Vec<ObjectId>,
}

/// The pictures blocks are drawn in, kept so that a block can be taken out of one, and what's to be looked at since the last break.
#[derive(Default)]
pub(crate) struct Pictures {
    of: HashMap<ObjectId, MeshData>,
    changed: Vec<(ObjectId, Range<usize>)>,
    kits: Vec<Option<Placed>>,
    /// Places in that whose kits went with the ground they stood on.
    free_kits: Vec<usize>,
    /// Blocks that may have lost what held them up.
    unsure: VecDeque<ObjectId>,
    /// What's been broken out of them, oldest first.
    rubble: VecDeque<ObjectId>,
    /// What nothing breaks until then (`Context::time`).
    spared: Vec<(ObjectId, f32)>,
}

/// Less than this, m, isn't left standing beside a hole.
const SLIVER: f32 = 0.06;
/// Blocks are touching if they're this near, m: what's laid on a floor can be 2 cm thick and only drawn.
const TOUCHING: f32 = 0.03;
/// How far a pane can be from what it's set in, m: the width of its frame, which is only drawn.
const FRAMED: f32 = 0.09;
/// How much of what a blow brings, short of breaking through, stays done: a wall gives way at the fourth or fifth like it.
const WEARS: f32 = 0.3;
/// The most pieces broken out of a building there are before the oldest that lie still are cleared away. A wall is a few dozen.
const MOST_RUBBLE: usize = 1400;
/// How long a frame may go on letting go of what's lost its support, in play: the rest comes down a frame later, as it does.
const A_FRAME: Duration = Duration::from_micros(1200);

/// A block taken out of whatever it was drawn in, in its own space with the world's axes.
struct Block {
    at: Vec3,
    turn: Quat,
    hull: Hull,
    mesh: MeshData,
    breaks: Destructible,
    material: Material,
    substance: Option<Substance>,
    friction: f32,
    density: f32,
    gives: Gives,
}

impl Block {
    /// What a side of it is faced with there.
    fn faced(&self, at: Vec3, normal: Vec3) -> Material {
        seen_at(&self.mesh, at, normal).map_or(self.material, |corners| corners[0].material())
    }
}

fn middle_of(hull: &Hull, face: &Face) -> Vec3 {
    face.indices.iter().map(|&i| hull.vertices[i as usize]).sum::<Vec3>() / face.indices.len() as f32
}

fn turned(hull: &Hull, turn: Quat) -> Hull {
    if turn == Quat::IDENTITY {
        return hull.clone();
    }
    let mut sides = hull.polygons();
    sides.iter_mut().flat_map(|side| &mut side.points).for_each(|p| *p = turn * *p);
    Hull::from_polygons(&sides).unwrap_or_else(|| hull.clone())
}

/// How much bending stress what holds a block at its side takes, Pa. Mortar lets go long before brick does.
fn holds_to(breaks: Destructible) -> f32 {
    match (breaks.failure, breaks.grain) {
        (Failure::Dent { .. }, _) => 2.0e8,
        (_, Grain::Across) => 3.0e5,
        _ => breaks.strength,
    }
}

/// Something solid that what's drawn can go with: which mesh it's drawn in and as which of that's indices, and the box round it.
pub(crate) struct Owner {
    pub(crate) mesh: usize,
    pub(crate) drawn: Range<usize>,
    pub(crate) low: Vec3,
    pub(crate) high: Vec3,
}

/// Has whatever's drawn in `meshes` that's no solid's own, a window's frame, a sign or the tiles on a floor, go with the solid it's on
/// or beside, cut where it goes from one to the next, so that nothing's left hanging in the air when what it was on has gone. `find`
/// says which solids have boxes that overlap one. Gives the meshes again with each solid's triangles together, and where they are.
pub(crate) fn share_out(meshes: &[MeshData], solids: &[Owner], find: impl Fn(Vec3, Vec3, &mut Vec<usize>) + Sync) -> (Vec<MeshData>, Vec<Range<usize>>) {
    /// How far off what it's on something can be, m: a door's frame stands out 0.14 from its wall.
    const ON: f32 = 0.16;
    let mut owned: Vec<Vec<bool>> = meshes.iter().map(|mesh| vec![false; mesh.indices.len() / 3]).collect();
    for solid in solids {
        owned[solid.mesh][solid.drawn.start / 3..solid.drawn.end / 3].fill(true);
    }
    let owner = |mesh: &MeshData, tri: &[u32; 3]| -> Vec<(Option<usize>, MeshData)> {
        let at = [tri[0], tri[1], tri[2]].map(|i| Vec3::from(mesh.vertices[i as usize].position));
        let (low, high) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
        let middle = (at[0] + at[1] + at[2]) / 3.0;
        let mut found = Vec::new();
        find(low - ON, high + ON, &mut found);
        let mut near: Vec<(f32, usize)> = found.into_iter().map(|k| (middle.distance(middle.clamp(solids[k].low, solids[k].high)), k)).collect();
        let mut left = extract(mesh, tri);
        // the nearest first, and of two it's as near to the smaller
        let size = |k: usize| (solids[k].high - solids[k].low).element_product();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(size(a.1).total_cmp(&size(b.1))));
        let Some(&(_, first)) = near.first() else { return vec![(None, left)] };
        let mut parts = Vec::new();
        for &(_, k) in &near {
            let (low, high) = (solids[k].low - ON, solids[k].high + ON);
            let mut inside = left;
            left = MeshData::default();
            for (normal, offset) in [(Vec3::X, high.x), (Vec3::Y, high.y), (Vec3::Z, high.z), (Vec3::NEG_X, -low.x), (Vec3::NEG_Y, -low.y), (Vec3::NEG_Z, -low.z)] {
                let [within, beyond] = part(&inside, normal, offset);
                inside = within;
                left.append(&beyond);
            }
            if !inside.indices.is_empty() {
                parts.push((Some(k), inside));
            }
            if left.indices.is_empty() {
                return parts;
            }
        }
        parts.push((Some(first), left));
        parts
    };
    type Shares = Vec<(Option<usize>, MeshData)>;
    let loose: Vec<(usize, Shares)> = meshes
        .par_iter()
        .zip(&owned)
        .enumerate()
        .flat_map_iter(|(m, (mesh, owned))| mesh.indices.as_chunks::<3>().0.iter().zip(owned).filter(|(_, &owned)| !owned).map(move |(tri, _)| (m, tri)).collect::<Vec<_>>())
        .map(|(m, tri)| (m, owner(&meshes[m], tri)))
        .collect();
    let mut trim: Vec<MeshData> = vec![MeshData::default(); solids.len()];
    let mut whole: Vec<MeshData> = vec![MeshData::default(); meshes.len()];
    for (m, parts) in loose {
        for (k, mesh) in parts {
            k.map_or(&mut whole[m], |k| &mut trim[k]).append(&mesh);
        }
    }
    // each solid's triangles all together, with what's on it after what it's drawn as
    let mut ranges = Vec::with_capacity(solids.len());
    for (solid, trim) in solids.iter().zip(&trim) {
        let to = &mut whole[solid.mesh];
        let from = to.indices.len();
        to.append(&extract(&meshes[solid.mesh], &meshes[solid.mesh].indices[solid.drawn.clone()]));
        to.append(trim);
        ranges.push(from..to.indices.len());
    }
    (whole, ranges)
}

impl Context {
    /// Draws `mesh`, which is in the world's space, as one thing, and keeps it for `build_in` to say what's in it.
    pub fn spawn_picture(&mut self, mesh: MeshData) -> ObjectId {
        let id = self.spawn_mesh(&mesh, Mat4::IDENTITY);
        self.pictures.of.insert(id, mesh);
        id
    }

    /// Puts up a building of `solids`, drawn as `meshes`, which are in the world's space. Whatever's drawn that's no solid's own goes
    /// with the one it's on or beside (see `share_out`). Gives how many pictures that made.
    pub fn raise(&mut self, meshes: Vec<MeshData>, solids: Vec<Solid>) -> usize {
        self.world.refresh_rays();
        let which: HashMap<BodyHandle, usize> = solids.iter().enumerate().filter_map(|(k, solid)| Some((self.objects.get(solid.id)?.body?, k))).collect();
        let owners: Vec<Owner> = solids
            .iter()
            .map(|solid| {
                let (low, high) = self.objects.get(solid.id).and_then(|o| self.world.body(o.body?)).map_or((Vec3::MAX, Vec3::MIN), |body| body.aabb());
                Owner { mesh: solid.mesh, drawn: solid.drawn.clone(), low, high }
            })
            .collect();
        let world = &self.world;
        let (whole, ranges) = share_out(&meshes, &owners, |low, high, near| world.query_aabb(low, high, |body| near.extend(which.get(&body))));
        let pictures: Vec<Option<ObjectId>> = whole.into_iter().map(|mesh| (!mesh.indices.is_empty()).then(|| self.spawn_picture(mesh))).collect();
        for (solid, range) in solids.into_iter().zip(ranges) {
            self.draw_in(solid.id, pictures[solid.mesh], range, solid.breaks, solid.gives);
        }
        pictures.iter().flatten().count()
    }

    /// Makes something fixed a block that's drawn as part of a picture, or as nothing if there isn't one.
    pub(crate) fn draw_in(&mut self, id: ObjectId, picture: Option<ObjectId>, range: Range<usize>, breaks: Destructible, gives: Gives) {
        let look = picture.map_or_else(|| Look::Own(Arc::default()), |picture| Look::Part(picture, range));
        self.make_built(id, look, breaks, gives);
    }

    /// Takes away a picture nothing's drawn in any more, and gives back what was kept of it.
    pub(crate) fn drop_picture(&mut self, id: ObjectId) -> Option<MeshData> {
        self.despawn(id);
        self.pictures.of.remove(&id)
    }

    /// Draws `mesh`, which the card has already, as a picture.
    pub(crate) fn hang_picture(&mut self, drawn: MeshId, mesh: MeshData) -> ObjectId {
        let id = self.objects.insert(Object::new(drawn, None, Material::CONCRETE));
        self.pictures.of.insert(id, mesh);
        id
    }

    /// Makes something fixed and convex that's drawn as the `indices` of a picture something that breaks. A body that doesn't say
    /// what it weighs weighs what things that break like it do.
    pub fn build_in(&mut self, id: ObjectId, picture: ObjectId, indices: Range<usize>, breaks: Destructible, gives: Gives) {
        self.make_built(id, Look::Part(picture, indices), breaks, gives);
    }

    fn make_built(&mut self, id: ObjectId, look: Look, breaks: Destructible, gives: Gives) {
        let Some(object) = self.objects.get_mut(id) else { return };
        let said = object.body.and_then(|body| self.world.body(body)).map_or(1000.0, |body| body.density);
        // a fixed body is 1000 kg/m³ unless it's told
        let density = if said == 1000.0 { breaks.weighs() } else { said };
        object.destructible = Some(breaks);
        object.built = Some(Box::new(Built { look, lump: false, gives, density, turn: Quat::IDENTITY, shelf: None }));
    }

    /// Stands a kit at `at`, turned by `turn`, with the boxes between `solids`, low and high corners in its own space, for things
    /// to bump into. Those of one `key` are drawn from the same mesh.
    pub fn spawn_kit(&mut self, key: u64, kit: &Arc<Kit>, at: Vec3, turn: Quat, solids: &[[Vec3; 2]]) {
        let boxes = kit.boxes(at, turn, solids);
        let made = boxes.iter().map(|bump| self.spawn_unseen(bump.body.clone(), bump.substance)).collect();
        self.stand_kit(key, kit, at, turn, &boxes, made);
    }

    /// Draws a kit whose boxes are in the world already, as `solids`, and gives which of the kits it is.
    pub(crate) fn stand_kit(&mut self, key: u64, kit: &Arc<Kit>, at: Vec3, turn: Quat, boxes: &[Bump], solids: Vec<ObjectId>) -> usize {
        let drawn = self.spawn_drawn(key, Mat4::from_rotation_translation(turn, at), || kit.mesh.clone());
        let which = self.pictures.free_kits.pop().unwrap_or_else(|| {
            self.pictures.kits.push(None);
            self.pictures.kits.len() - 1
        });
        for (&id, bump) in solids.iter().zip(boxes) {
            self.make_built(id, Look::Kit(which), bump.breaks, Gives::Through);
        }
        self.pictures.kits[which] = Some(Placed { kit: kit.clone(), at, turn, drawn, solids });
        which
    }

    /// Whether a kit's as it was stood.
    pub(crate) fn is_whole(&self, kit: usize) -> bool {
        self.pictures.kits.get(kit).is_some_and(Option::is_some)
    }

    /// Takes away a kit whose boxes are seen to by whoever put them there.
    pub(crate) fn drop_kit(&mut self, kit: usize) {
        if let Some(placed) = self.pictures.kits.get_mut(kit).and_then(Option::take) {
            self.despawn(placed.drawn);
            self.pictures.free_kits.push(kit);
        }
    }

    /// Makes each part of a kit a block of its own, standing where it was.
    fn take_apart(&mut self, which: usize) -> Vec<ObjectId> {
        let Some(placed) = self.pictures.kits.get_mut(which).and_then(Option::take) else { return Vec::new() };
        self.despawn(placed.drawn);
        placed.solids.into_iter().for_each(|id| self.despawn(id));
        let Placed { kit, at, turn, .. } = placed;
        let mut blocks = Vec::with_capacity(kit.parts.len());
        for part in &kit.parts {
            blocks.push(self.stand_part(part, extract(&kit.mesh, &kit.mesh.indices[part.drawn.clone()]), at, turn));
        }
        blocks
    }

    /// Stands one part of something at `at`, turned by `turn`, by itself, drawn as `mesh`, which is in that thing's space.
    pub(crate) fn stand_part(&mut self, part: &Part, mut mesh: MeshData, at: Vec3, turn: Quat) -> ObjectId {
        for v in &mut mesh.vertices {
            v.position = (turn * Vec3::from(v.position)).to_array();
            v.normal = (turn * Vec3::from(v.normal)).to_array();
            if v.surface != Surface::Print as u32 {
                v.rest = v.position;
            }
        }
        let middle = turn * ((part.low + part.high) * 0.5);
        shift(&mut mesh, -middle);
        let hull = turned(&Hull::cuboid((part.high - part.low) * 0.5), turn);
        let material = mesh.vertices.first().map_or(Material::CONCRETE, |v| v.material());
        let block = Block {
            at: at + middle,
            turn,
            hull: hull.clone(),
            mesh: MeshData::default(),
            breaks: part.breaks,
            material,
            substance: Some(part.substance),
            friction: 0.6,
            density: part.density,
            gives: part.gives,
        };
        self.stand(&block, hull, Vec3::ZERO, mesh)
    }

    /// Nothing breaks this for so many seconds: what somebody's standing on, while a power of theirs brings things down all round them.
    pub(crate) fn spare(&mut self, id: ObjectId, seconds: f32) {
        let time = self.time;
        self.pictures.spared.retain(|spared| time < spared.1);
        self.pictures.spared.push((id, time + seconds));
    }

    /// Has these looked at for what holds them up, with what they touch.
    pub(crate) fn unsettle(&mut self, blocks: &[ObjectId]) {
        self.pictures.unsure.extend(blocks);
        self.settle_now();
    }

    /// A blow of `impact` N·s on a block of a building. Whether it went through.
    pub(crate) fn hit_built(&mut self, id: ObjectId, point: Vec3, dir: Vec3, impact: f32) -> bool {
        self.hit_built_over(id, point, dir, impact, 0.0)
    }

    /// The same of a blow spread over about `spread` m.
    pub(crate) fn hit_built_over(&mut self, id: ObjectId, point: Vec3, dir: Vec3, impact: f32, spread: f32) -> bool {
        if self.pictures.spared.iter().any(|&(spared, until)| spared == id && self.time < until) {
            return false;
        }
        let Some(object) = self.objects.get_mut(id) else { return false };
        let (Some(breaks), Some(handle), Some(built)) = (object.destructible, object.body, &object.built) else { return false };
        let kit = if let Look::Kit(which) = built.look { Some(which) } else { None };
        let breaks = match kit.and_then(|which| self.pictures.kits.get(which)?.as_ref()).and_then(|placed| placed.nearest(point)) {
            Some(part) => part.breaks,
            None => breaks,
        };
        let holds = (breaks.toughness + object.hardened).max(breaks.toughness * 0.1);
        if impact < holds {
            if !matches!(breaks.failure, Failure::Dent { .. }) {
                object.hardened -= impact * WEARS;
            }
            if let Some(body) = self.world.body(handle).cloned() {
                self.spall(&body, breaks, point, -dir, (2e-5 * impact / breaks.toughness).min(1e-4));
            }
            return false;
        }
        if let Some(which) = kit {
            let parts = self.take_apart(which);
            let far = |id: &ObjectId| self.objects.get(*id).and_then(|o| self.world.body(o.body?)).map_or(f32::MAX, |body| {
                let (low, high) = body.aabb();
                point.distance(point.clamp(low, high))
            });
            let struck = parts.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b)));
            self.pictures.unsure.extend(parts);
            let through = struck.is_some_and(|struck| self.hit_built_over(struck, point, dir, impact, spread));
            self.settle_now();
            return through;
        }
        if self.objects.get(id).and_then(|o| o.built.as_ref()).is_some_and(|built| built.gives == Gives::Whole) {
            let round = self.beside(id);
            if let Some(body) = self.loosen(id).and_then(|id| self.objects.get(id)?.body).and_then(|body| self.world.body_mut(body)) {
                // what it took to break it loose isn't there to throw it
                let push = (impact - holds * 0.5).min(body.mass() * 12.0);
                body.apply_impulse(dir * push, point);
            }
            self.pictures.unsure.extend(round);
            self.settle_now();
            return true;
        }
        if let Failure::Dent { stiffness, max_depth } = breaks.failure {
            self.stamp(id);
            let depth = ((impact - holds) / stiffness).min(max_depth);
            if let Some(object) = self.objects.get_mut(id) {
                object.hardened += depth * stiffness * 0.5;
            }
            self.dent(id, point, dir, depth, spread);
            return true;
        }
        self.break_through(id, point, dir, impact, impact / holds);
        true
    }

    /// Takes a block out of what it's drawn in.
    fn lift(&mut self, id: ObjectId) -> Option<Block> {
        let object = self.objects.get(id)?;
        let (built, breaks) = (object.built.as_ref()?, object.destructible?);
        let body = self.world.body(object.body?)?;
        let Shape::Hull(hull) = &body.shape else { return None };
        let hull = turned(hull, body.rotation);
        let mesh = match &built.look {
            Look::Part(picture, indices) => {
                let whole = self.pictures.of.get(picture)?;
                let mut mesh = extract(whole, &whole.indices[indices.clone()]);
                shift(&mut mesh, -body.position);
                mesh
            }
            Look::Own(mesh) => (**mesh).clone(),
            Look::Kit(_) => return None,
        };
        // what most of it's faced with is what its pieces are where nothing says
        let sides = hull.faces.iter().max_by(|a, b| area(&hull, a).total_cmp(&area(&hull, b)))?;
        let material = seen_at(&mesh, middle_of(&hull, sides), sides.normal).map_or(object.material, |corners| corners[0].material());
        let block = Block {
            at: body.position,
            turn: body.rotation * built.turn,
            hull,
            mesh,
            breaks,
            material,
            substance: object.substance,
            friction: body.friction,
            density: built.density,
            gives: built.gives,
        };
        self.take_out(id);
        Some(block)
    }

    /// Takes a block out of the picture it's drawn in: no triangle's drawn that has all its corners the same.
    fn take_out(&mut self, id: ObjectId) {
        let Some(Look::Part(picture, indices)) = self.objects.get(id).and_then(|o| o.built.as_ref()).map(|built| built.look.clone()) else { return };
        if let Some(mesh) = self.pictures.of.get_mut(&picture) {
            mesh.indices[indices.clone()].fill(0);
            self.pictures.changed.push((picture, indices));
        }
    }

    /// Has a sheet of metal drawn by itself, as something that dents.
    fn stamp(&mut self, id: ObjectId) {
        if self.objects.get(id).is_none_or(|object| object.dent.is_some()) {
            return;
        }
        let Some(block) = self.lift(id) else { return };
        let mut dent = DentMesh::new(&block.hull, block.material, block.breaks.inner, 0.15);
        dent.finest = 0.04;
        for v in &mut dent.mesh.vertices {
            // painted as it was; what was printed on it isn't, since a dent goes by where each point of it was
            let seen = seen_at(&block.mesh, Vec3::from(v.position), Vec3::from(v.normal)).filter(|c| c[0].surface != Surface::Print as u32);
            if let Some([corner, ..]) = seen {
                (v.color, v.roughness, v.metallic, v.surface) = (corner.color, corner.roughness, corner.metallic, corner.surface);
            }
        }
        // slats, trim and whatever else stands off its sides dents along with it
        let off = |v: &Vertex| block.hull.faces.iter().map(|side| side.normal.dot(Vec3::from(v.position)) - side.offset).fold(f32::MIN, f32::max);
        // and what's no box but drawn as one to bump into, an I-beam or a post, dents as what it is
        let sides: f32 = block.hull.faces.iter().map(|side| area(&block.hull, side)).sum();
        let boxy = block.mesh.indices.as_chunks::<3>().0.iter().filter(|tri| tri.iter().all(|&i| off(&block.mesh.vertices[i as usize]).abs() < 0.002)).map(|tri| {
            let at = [tri[0], tri[1], tri[2]].map(|i| Vec3::from(block.mesh.vertices[i as usize].position));
            (at[1] - at[0]).cross(at[2] - at[0]).length() * 0.5
        }).sum::<f32>() > sides * 0.6;
        if !boxy {
            dent.bare();
        }
        let off = |v: &Vertex| !boxy || off(v) > 0.002;
        let trim: Vec<u32> = block.mesh.indices.as_chunks::<3>().0.iter().filter(|tri| tri.iter().all(|&i| block.mesh.vertices[i as usize].surface != Surface::Print as u32) && tri.iter().any(|&i| off(&block.mesh.vertices[i as usize]))).flatten().copied().collect();
        if !trim.is_empty() {
            dent.dress(&extract(&block.mesh, &trim));
        }
        let mesh = self.renderer.create_mesh(&dent.mesh);
        let Some(object) = self.objects.get_mut(id) else { return };
        self.renderer.remove_mesh(object.mesh);
        (object.mesh, object.material, object.detail_origin, object.tire_surface) = (mesh, block.material, block.at, None);
        if let Some(built) = &mut object.built {
            // the dented mesh is what's drawn of it from now on
            (built.look, built.turn) = (Look::Own(Arc::default()), block.turn);
        }
        object.dent = Some(Box::new(dent));
        if let Some(body) = object.body.and_then(|body| self.world.body_mut(body)) {
            (body.shape, body.rotation) = (Shape::Hull(Arc::new(block.hull)), Quat::IDENTITY);
        }
    }

    /// What's left of a sheet that's been torn in two goes on standing while something holds it.
    pub(crate) fn torn_from_built(&mut self, built: Built, pieces: &[ObjectId]) {
        for &piece in pieces {
            if let Some(object) = self.objects.get_mut(piece) {
                object.built = Some(Box::new(Built { look: Look::Own(Arc::default()), ..built.clone() }));
                self.pictures.unsure.push_back(piece);
            }
        }
        self.settle_now();
    }

    /// Knocks a hole in a block round `point`, wider the more times over what it could take the blow was.
    fn break_through(&mut self, id: ObjectId, point: Vec3, dir: Vec3, impact: f32, over: f32) {
        if self.is_lump(id) {
            if let Some(out) = self.loosen(id) {
                self.damage(out, point, dir, impact);
            }
            return;
        }
        let Some(block) = self.lift(id) else { return };
        let round = self.beside(id);
        self.despawn(id);
        // Estimates: a hole a couple of bricks across at the least, as a sledgehammer makes, and a car's or a charge's a couple
        // of meters. It takes work to break more of it, which goes as the area broken round it.
        let reach = (0.16 * over.sqrt()).clamp(0.16, 1.1);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| block.turn * axis);
        let along = |p: Vec3| Vec3::new(p.dot(axes[0]), p.dot(axes[1]), p.dot(axes[2]));
        let (first, last) = block.hull.vertices.iter().map(|&v| along(v)).fold((Vec3::MAX, Vec3::MIN), |(low, high), v| (low.min(v), high.max(v)));
        let at = along(point - block.at).clamp(first, last);
        let (mut low, mut high) = (at - reach, at + reach);
        for axis in 0..3 {
            // through anything no thicker than the hole is wide
            let thin = last[axis] - first[axis] <= reach * 2.0;
            if thin || low[axis] < first[axis] + SLIVER {
                low[axis] = first[axis];
            }
            if thin || high[axis] > last[axis] - SLIVER {
                high[axis] = last[axis];
            }
        }
        let sides: Vec<(Vec3, f32)> = if block.gives == Gives::Dug {
            self.crater(point - block.at, reach, first.y)
        } else {
            (0..3).flat_map(|k| [(-axes[k], -low[k], -first[k]), (axes[k], high[k], last[k])]).filter(|&(_, edge, end)| end - edge > 1e-4).map(|(normal, edge, _)| (normal, edge)).collect()
        };
        // what's left of it either side of the hole, one way and then the next
        let mut left = Vec::new();
        let mut hole = Some(Piece::new(&block.hull, block.mesh.clone()));
        for (normal, edge) in sides {
            let Some(piece) = hole.take() else { break };
            let (inside, beyond) = piece.split(normal, edge);
            if let Some((chunk, mesh)) = beyond.and_then(|piece| piece.finish(block.breaks.inner)) {
                if chunk.volume > 2e-5 {
                    left.push(self.stand(&block, chunk.hull, chunk.center, mesh));
                }
            }
            hole = inside;
        }
        if let Some((chunk, mesh)) = hole.and_then(|piece| piece.finish(block.breaks.inner)) {
            // earth crumbles from the sides of a crater, and leaves no lumps standing out of them
            let round = block.gives != Gives::Dug;
            let more = [low.cmpgt(first + 1e-4), high.cmplt(last - 1e-4)].map(|more| if round { more } else { glam::BVec3::FALSE });
            left.extend(self.break_out(&block, chunk, mesh, axes, more, axes[0] * at.x + axes[1] * at.y + axes[2] * at.z, reach, dir * impact));
        }
        // lumps left by a hole beside this one had nothing much holding them before
        let mut lumps = Vec::new();
        self.world.query_aabb(point - reach, point + reach, |body| lumps.extend(self.objects_of(body).filter(|&id| self.is_lump(id) && self.world.body(body).is_some_and(|b| b.position.distance(point) < reach))));
        for lump in lumps.into_iter().filter(|lump| !left.contains(lump)) {
            self.loosen(lump);
        }
        // whatever that was all that held up
        self.pictures.unsure.extend(left.into_iter().chain(round));
        self.settle_now();
    }

    /// The sides of a crater `reach` m across its lip from the middle at `at`, as planes facing out of it: a bowl with a dozen uneven sides
    /// sloping in to about a third as wide, half as deep as that's wide and never as deep as `under`.
    fn crater(&mut self, at: Vec3, reach: f32, under: f32) -> Vec<(Vec3, f32)> {
        const SIDES: usize = 11;
        let mut rng = Rng::new(self.next_seed());
        let deep = (reach * 0.55).min(at.y - under - 0.12).max(0.02);
        let sides = (0..SIDES).map(|k| {
            let (turn, lip) = ((k as f32 + 0.5 * rng.f32()) / SIDES as f32 * std::f32::consts::TAU, reach * rng.range(0.78, 1.08));
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let normal = (out * deep - Vec3::Y * lip * 0.65).normalize();
            (normal, normal.dot(at + out * lip))
        });
        sides.chain([(Vec3::NEG_Y, deep - at.y)]).collect()
    }

    /// Breaks up what's come out of a hole, struck at `at` in its block's space. The lumps round its edge, where there's `more` of the
    /// block for them to hold to, stay in it, so that it's as ragged as a hole is. Returns those.
    #[allow(clippy::too_many_arguments)]
    fn break_out(&mut self, block: &Block, hole: Chunk, mesh: MeshData, axes: [Vec3; 3], more: [glam::BVec3; 2], at: Vec3, reach: f32, push: Vec3) -> Vec<ObjectId> {
        /// How far out from the middle of the hole a lump has to be to stay, for how far the hole goes. An estimate.
        const STAYS: f32 = 0.74;
        const PIECES: usize = 18;
        /// How many lumps there are round the edge, besides one in each corner.
        const ROUND: usize = 11;
        let breaks = block.breaks;
        let seen = Arc::new(mesh);
        let seed = self.next_seed();
        let mut sites = scatter_sites(&hole.hull, at - hole.center, PIECES, seed);
        // the edge is broken all round, across the two ways the block goes on: left to chance, one through something thin came out
        // with straight sides
        let mut across: Vec<usize> = (0..3).filter(|&k| more[0].test(k) || more[1].test(k)).collect();
        across.truncate(2);
        if let [a, b] = across[..] {
            let mut rng = Rng::new(seed ^ 0x51DE);
            let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(u, v)| Vec2::new(u, v) * 0.98);
            let round = (0..ROUND).map(|k| Vec2::from_angle((k as f32 + 0.6 * rng.f32()) / ROUND as f32 * std::f32::consts::TAU) * rng.range(0.86, 1.04));
            let edge: Vec<Vec3> = round.chain(corners).map(|p| at - hole.center + (axes[a] * p.x + axes[b] * p.y) * reach).filter(|&p| hole.hull.contains(p)).collect();
            sites.extend(edge);
        }
        let chunks = voronoi(&hole.hull, &sites, Vec3::ONE);
        // only to the sides there's more of it on
        let stays = |center: Vec3| {
            let off = hole.center + center - at;
            let toward = Vec3::from_array([0, 1, 2].map(|k| {
                let off = off.dot(axes[k]);
                if more[usize::from(off > 0.0)].test(k) { off / reach } else { 0.0 }
            }));
            toward.length() > STAYS
        };
        let (mut stay, mut go): (Vec<Chunk>, Vec<Chunk>) = chunks.into_iter().partition(|chunk| stays(chunk.center));
        if go.len() < 2 {
            go.append(&mut stay);
        }
        let mut left = Vec::new();
        for chunk in stay {
            let from = hole.center + chunk.center;
            let mut mesh = hull_mesh_with(&chunk.hull, |face| if face.interior { breaks.inner } else { block.faced(from + middle_of(&chunk.hull, face), face.normal) });
            print_on(&mut mesh, &block.mesh, from);
            let id = self.stand(block, chunk.hull, from, mesh);
            if let Some(built) = self.objects.get_mut(id).and_then(|object| object.built.as_mut()) {
                built.lump = true;
            }
            left.push(id);
        }
        let mass = go.iter().map(|chunk| chunk.volume).sum::<f32>() * block.density;
        let kick = (push / mass.max(1.0) * 0.5).clamp_length_max(12.0);
        self.gore.dust(block.at + at, -push.normalize_or_zero(), breaks.inner.color, (reach * 4.0).min(3.0));
        // it's one loose thing for as long as it takes to break it
        let whole = Body::new_static(Shape::Hull(Arc::new(hole.hull))).with_position(block.at + hole.center).with_friction(block.friction).with_density(block.density);
        let handle = self.world.add_body(whole);
        let nothing = self.renderer.create_mesh(&MeshData::default());
        let out = self.objects.insert(Object { detail_origin: block.at + hole.center, substance: block.substance, seen: Some((seen, Vec3::ZERO)), ..Object::new(nothing, Some(handle), block.material) });
        self.world.set_user_data(handle, out.to_bits());
        // What was between them has gone to dust. Cut to fit exactly they'd stay where they were, wedged in the hole like the last
        // pieces of a jigsaw.
        const FITS: f32 = 0.92;
        for chunk in &mut go {
            chunk.hull = chunk.hull.scaled(FITS);
        }
        let fragments = self.world.replace_with_chunks(handle, go, |_, _| false);
        if fragments.is_empty() {
            self.despawn(out);
            return left;
        }
        self.replace_with_fragments(out, breaks, &fragments, Break { kick, ..Break::at(block.at + at) });
        let middle = block.at + hole.center;
        // the ground has nowhere to go but back up and out: an estimate, from how far a small charge scatters it
        let thrown = (push.length() / mass.max(1.0) * 3.0).clamp(1.0, 7.0);
        for (k, fragment) in fragments.into_iter().enumerate() {
            self.pictures.rubble.extend(self.object_of(fragment.body));
            if let Some(body) = self.world.body_mut(fragment.body) {
                body.linear_velocity += if block.gives == Gives::Dug {
                    let out = (body.position - middle).with_y(0.0).normalize_or_zero();
                    (Vec3::Y + out * 0.55) * thrown * (0.55 + 0.15 * (k % 4) as f32)
                } else {
                    kick
                };
                body.wake();
            }
        }
        left
    }

    /// Lets go of something fixed, whole.
    fn loosen(&mut self, id: ObjectId) -> Option<ObjectId> {
        let object = self.objects.get(id)?;
        let built = object.built.as_deref()?;
        let old = object.body?;
        let cloth = built.gives == Gives::Whole && object.substance == Some(Substance::Soft) && object.destructible.is_some_and(|d| matches!(d.failure, Failure::Crumble { .. }));
        if let Some(shelf) = built.shelf {
            self.racks.let_go(shelf);
        }
        let (density, own) = (built.density, matches!(built.look, Look::Own(_)));
        let fixed = self.world.body(old)?;
        let friction = fixed.friction;
        // drawn by itself already, only its body changes
        let (hull, at, turn) = if own {
            let Shape::Hull(hull) = &fixed.shape else { return None };
            (hull.clone(), fixed.position, fixed.rotation)
        } else {
            let block = self.lift(id)?;
            let mesh = self.renderer.create_mesh(&block.mesh);
            let object = self.objects.get_mut(id)?;
            self.renderer.remove_mesh(object.mesh);
            (object.mesh, object.material, object.detail_origin, object.tire_surface) = (mesh, block.material, block.at, None);
            object.built = Some(Box::new(Built { look: Look::Own(Arc::new(block.mesh)), lump: false, gives: block.gives, density, turn: block.turn, shelf: None }));
            (Arc::new(block.hull), block.at, Quat::IDENTITY)
        };
        let loose = Body::new_dynamic(Shape::Hull(hull), density).with_position(at).with_rotation(turn).with_friction(friction);
        let handle = self.world.add_body(loose);
        self.world.remove_body(old);
        self.world.set_user_data(handle, id.to_bits());
        let object = self.objects.get_mut(id)?;
        object.body = Some(handle);
        if let Some(Look::Own(mesh)) = object.built.take().map(|built| built.look) {
            object.seen = Some((mesh, Vec3::ZERO));
        }
        if cloth {
            // cloth only falls
            object.destructible = None;
        }
        object.hardened = object.hardened.max(0.0);
        Some(id)
    }

    fn is_lump(&self, id: ObjectId) -> bool {
        self.objects.get(id).and_then(|o| o.built.as_ref()).is_some_and(|built| built.lump)
    }

    fn objects_of(&self, body: BodyHandle) -> Option<ObjectId> {
        self.object_of(body).filter(|&id| self.objects.get(id).is_some_and(|o| o.built.is_some()))
    }

    /// The other blocks a block touches, and the panes of glass set in it.
    fn beside(&self, id: ObjectId) -> Vec<ObjectId> {
        let mut round = Vec::new();
        if let Some((low, high)) = self.objects.get(id).and_then(|o| self.world.body(o.body?)).map(|b| b.aabb()) {
            self.world.query_aabb(low - FRAMED, high + FRAMED, |body| {
                let fixed = self.world.body(body).is_some_and(|b| b.kind == BodyKind::Static);
                round.extend(self.object_of(body).filter(|&other| fixed && other != id && self.objects.get(other).is_some_and(|o| o.built.is_some() || o.destructible.is_some_and(|d| d.is_glass()))));
            });
        }
        round
    }

    /// Whether a fixed pane still has anything round it to be set in.
    fn is_glazed(&self, id: ObjectId) -> bool {
        let Some(body) = self.objects.get(id).and_then(|o| self.world.body(o.body?)).filter(|body| body.kind == BodyKind::Static) else { return true };
        let (low, high) = body.aabb();
        let mut held = false;
        self.world.query_aabb(low - FRAMED, high + FRAMED, |other| {
            let frame = self.object_of(other).and_then(|id| self.objects.get(id)).is_some_and(|o| !o.destructible.is_some_and(|d| d.is_glass()));
            held |= frame && self.world.body(other).is_some_and(|b| b.kind != BodyKind::Dynamic && !matches!(b.shape, Shape::Plane));
        });
        held
    }

    /// Some of a block by itself, `hull` about `from` in the block's own space, drawn as `mesh`.
    fn stand(&mut self, block: &Block, hull: Hull, from: Vec3, mesh: MeshData) -> ObjectId {
        let at = block.at + from;
        let body = Body::new_static(Shape::Hull(Arc::new(hull))).with_position(at).with_friction(block.friction).with_density(block.density);
        let id = self.spawn_with_mesh(body, mesh.clone(), block.material);
        let object = self.objects.get_mut(id).unwrap();
        // patterns are laid by where things are in the world, as they were in the picture
        object.detail_origin = at;
        object.destructible = Some(block.breaks);
        object.substance = block.substance;
        object.built = Some(Box::new(Built { look: Look::Own(Arc::new(mesh)), lump: false, gives: block.gives, density: block.density, turn: block.turn, shelf: None }));
        id
    }

    /// Outside play nothing waits for the next frame.
    fn settle_now(&mut self) {
        if !self.can_wait() {
            self.settle_built();
        }
    }

    /// Lets go of those blocks that nothing holds any more: that touch nothing fixed but others in the same case, or are held too
    /// far to one side of their middle for what holds them. Whatever those held up is looked at next.
    pub(crate) fn settle_built(&mut self) {
        let started = Instant::now();
        let mut held: HashSet<ObjectId> = HashSet::default();
        let mut looked = false;
        while !(looked && self.can_wait() && started.elapsed() > A_FRAME) {
            let Some(start) = self.pictures.unsure.pop_front() else { break };
            looked = true;
            let Some(object) = self.objects.get(start) else { continue };
            let Some(built) = &object.built else {
                if object.destructible.is_some_and(|d| d.is_glass()) && !self.is_glazed(start) {
                    // with no frame left round it, it's down
                    let at = object.body.and_then(|body| self.world.body(body)).map_or(Vec3::ZERO, |body| body.position);
                    self.damage(start, at, Vec3::NEG_Y, 40.0);
                }
                continue;
            };
            if built.gives == Gives::Dug {
                continue;
            }
            let lump = built.lump;
            let falls = if held.contains(&start) {
                if lump || self.balances(start) { Vec::new() } else { vec![start] }
            } else {
                let (joined, stands) = self.held_with(start, &held);
                if !stands {
                    joined
                } else {
                    held.extend(joined);
                    if lump || self.balances(start) { Vec::new() } else { vec![start] }
                }
            };
            if falls.is_empty() {
                continue;
            }
            held.clear();
            for id in falls {
                let round = self.beside(id);
                match self.objects.get(id).and_then(|o| o.built.as_ref()).map(|built| built.look.clone()) {
                    Some(Look::Kit(which)) => {
                        let parts = self.take_apart(which);
                        self.pictures.unsure.extend(parts);
                    }
                    Some(_) => drop(self.loosen(id)),
                    None => {}
                }
                self.pictures.unsure.extend(round);
            }
        }
        while self.pictures.rubble.len() > MOST_RUBBLE {
            // the oldest that lies still, or has gone already; if none of the first few does, it can wait
            let still = |&id: &ObjectId| self.objects.get(id).and_then(|o| self.world.body(o.body?)).is_none_or(|body| !body.is_dynamic() || body.is_sleeping());
            let Some(k) = self.pictures.rubble.iter().take(60).position(still) else { break };
            if let Some(id) = self.pictures.rubble.remove(k) {
                self.despawn(id);
            }
        }
    }

    /// The blocks one's joined to through others, and whether any of them is held up: by the ground, by something else that's
    /// fixed, or by one that's `held`. It stops as soon as it knows, and takes a great many blocks to be a building.
    fn held_with(&self, start: ObjectId, held: &HashSet<ObjectId>) -> (Vec<ObjectId>, bool) {
        const A_BUILDING: usize = 400;
        let mut seen: HashSet<ObjectId> = HashSet::default();
        seen.insert(start);
        let mut found = vec![start];
        let mut k = 0;
        while k < found.len() {
            let Some(body) = self.objects.get(found[k]).and_then(|o| self.world.body(o.body?)) else {
                k += 1;
                continue;
            };
            k += 1;
            let (low, high) = body.aabb();
            let clings = self.is_lump(found[k - 1]);
            let mut stands = found.len() > A_BUILDING;
            self.world.query_aabb(low - TOUCHING, high + TOUCHING, |other| {
                let Some(id) = self.object_of(other).filter(|&id| self.world.body(other).is_some_and(|b| b.kind == BodyKind::Static) && (clings || !self.is_lump(id))) else { return };
                let Some(object) = self.objects.get(id) else { return };
                match &object.built {
                    // glass holds nothing up, and a plane goes on for ever, so its box is round everything there is
                    None => {
                        let under = self.world.body(other).is_none_or(|b| !matches!(b.shape, Shape::Plane) || low.y < b.position.y + TOUCHING);
                        // a bay of shelving can be broken up, but until it is it stands there
                        stands |= (object.destructible.is_none() || object.rack.is_some()) && under;
                    }
                    Some(built) if built.gives == Gives::Dug || held.contains(&id) || clings && !built.lump => stands = true,
                    Some(_) => {
                        if seen.insert(id) {
                            found.push(id);
                        }
                    }
                }
            });
            if stands {
                return (found, true);
            }
        }
        (found, false)
    }

    /// Whether what a block touches can carry it. It rests on what's under it, hangs from what's over it and is stuck to what's
    /// beside it. While its middle is between those it stays; past them its weight turns it about the nearest, and what it's
    /// stuck by at its side is all that stops it: M = σ·b·h²/6 for a join b wide and h high.
    fn balances(&self, id: ObjectId) -> bool {
        let Some((object, body)) = self.objects.get(id).and_then(|o| Some((o, self.world.body(o.body?)?))) else { return true };
        let (Some(breaks), Some(built), Shape::Hull(hull)) = (object.destructible, &object.built, &body.shape) else { return true };
        let (low, high) = body.aabb();
        let sticks = holds_to(breaks);
        let (mut footing, mut holds): (Option<(Vec2, Vec2)>, f32) = (None, 0.0);
        self.world.query_aabb(low - TOUCHING, high + TOUCHING, |other| {
            let Some((by, other)) = self.object_of(other).filter(|&other| other != id).and_then(|by| Some((self.objects.get(by)?, self.world.body(other)?))) else { return };
            if other.kind != BodyKind::Static || by.destructible.is_some_and(|d| d.is_glass()) || by.built.as_ref().is_some_and(|b| b.lump) {
                return;
            }
            if matches!(other.shape, Shape::Plane) {
                if low.y < other.position.y + TOUCHING {
                    footing = Some((low.xz(), high.xz()));
                }
                return;
            }
            let (a, b) = other.aabb();
            let (from, to) = (low.max(a), high.min(b));
            let shares = to - from;
            let axis = (0..3).min_by(|&i, &j| shares[i].total_cmp(&shares[j])).unwrap();
            // an edge or a corner holds nothing, but a wire's no wider than it is
            let thinner = (high - low).min(b - a) * 0.5;
            if (0..3).any(|k| k != axis && shares[k] < thinner[k].min(0.02)) {
                return;
            }
            let (from_flat, to_flat) = (from.min(to).xz(), from.max(to).xz());
            footing = Some(footing.map_or((from_flat, to_flat), |(low, high)| (low.min(from_flat), high.max(to_flat))));
            if axis != 1 {
                holds += sticks * shares[2 - axis] * shares.y * shares.y / 6.0;
            }
        });
        let Some((from, to)) = footing else { return false };
        let middle = body.position.xz();
        let past = (from - middle).max(middle - to).max(Vec2::ZERO).length();
        past < 0.02 || hull.volume() * built.density * 9.81 * past <= holds
    }

    /// Draws again the pictures blocks have been taken out of since the last frame.
    pub(crate) fn redraw_pictures(&mut self) {
        for (id, indices) in std::mem::take(&mut self.pictures.changed) {
            if let Some(object) = self.objects.get(id) {
                self.renderer.blank_triangles(object.mesh, indices);
            }
        }
    }
}

impl Placed {
    /// The part of it nearest a point in the world.
    fn nearest(&self, point: Vec3) -> Option<&Part> {
        let at = self.turn.inverse() * (point - self.at);
        let far = |part: &Part| at.distance_squared(at.clamp(part.low, part.high));
        self.kit.parts.iter().min_by(|a, b| far(a).total_cmp(&far(b)))
    }
}

fn area(hull: &Hull, face: &Face) -> f32 {
    let at = |k: usize| hull.vertices[face.indices[k] as usize];
    (1..face.indices.len() - 1).map(|k| (at(k) - at(0)).cross(at(k + 1) - at(0)).length() * 0.5).sum()
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::context::tests::with_test_context;

    /// A wall 4 m long, 3 high and 0.3 thick on the ground, with a slab a metre deep along its top.
    fn walled(ctx: &mut Context) -> [ObjectId; 2] {
        ctx.clear();
        ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
        let block = |ctx: &mut Context, half: Vec3, at: Vec3| {
            let hull = Hull::cuboid(half);
            let mut mesh = hull_mesh_with(&hull, |_| Material::BRICK);
            mesh.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) + at).to_array());
            let count = mesh.indices.len();
            let picture = ctx.spawn_picture(mesh);
            let id = ctx.spawn_road_surface(Body::new_static(Shape::cuboid(half)).with_position(at), 1.0, 0.0);
            ctx.build_in(id, picture, 0..count, Destructible { toughness: 200.0, ..Destructible::brick() }, Gives::Through);
            id
        };
        [block(ctx, Vec3::new(2.0, 1.5, 0.15), Vec3::Y * 1.5), block(ctx, Vec3::new(2.0, 0.1, 0.5), Vec3::Y * 3.1)]
    }

    fn standing(ctx: &Context) -> (usize, f32) {
        let built = ctx.objects.iter().filter(|(_, o)| o.built.is_some());
        let volume = |b: &Body| if let Shape::Hull(hull) = &b.shape { hull.volume() } else { 0.0 };
        built.filter_map(|(_, o)| ctx.world.body(o.body?)).fold((0, 0.0), |(count, all), b| (count + 1, all + volume(b)))
    }

    #[test]
    fn a_blow_knocks_a_hole_and_the_rest_stands() {
        with_test_context(|ctx| {
            let [wall, _] = walled(ctx);
            let whole = standing(ctx).1;
            assert!(!ctx.damage(wall, Vec3::new(0.0, 1.5, 0.15), Vec3::NEG_Z, 90.0), "a sledgehammer went through it first time");
            assert_eq!(standing(ctx).0, 2);
            assert!(ctx.damage(wall, Vec3::new(0.0, 1.5, 0.15), Vec3::NEG_Z, 1500.0));
            let (count, left) = standing(ctx);
            assert!(count > 5, "{count} blocks: four round the hole and the slab, and the lumps along its edge");
            assert!(left < whole - 0.05 && left > whole * 0.8, "{left} m³ of {whole} left");
            assert!(ctx.world.raycast(Vec3::new(0.0, 1.5, 3.0), Vec3::NEG_Z, 6.0).is_none_or(|hit| ctx.world.body(hit.body).is_some_and(|b| b.is_dynamic())), "there's no hole");
        });
    }

    #[test]
    fn enough_blows_get_through() {
        with_test_context(|ctx| {
            walled(ctx);
            let at = Vec3::new(0.5, 1.2, 0.15);
            let through = (1..20).find(|_| {
                let wall = ctx.world.raycast(at + Vec3::Z, Vec3::NEG_Z, 2.0).and_then(|hit| ctx.object_of(hit.body)).unwrap();
                ctx.damage(wall, at, Vec3::NEG_Z, 90.0)
            });
            assert!(through.is_some_and(|blows| (3..8).contains(&blows)), "through at {through:?}");
        });
    }

    #[test]
    fn what_nothing_holds_up_comes_down() {
        with_test_context(|ctx| {
            walled(ctx);
            // the whole foot of the wall goes, a couple of metres at a time
            for x in [-1.5, 0.5, 1.9] {
                let hit = ctx.world.raycast_filtered(Vec3::new(x, 0.3, 2.0), Vec3::NEG_Z, 3.0, |_, b| !b.is_dynamic());
                let id = hit.and_then(|hit| ctx.object_of(hit.body)).expect("the wall's foot");
                ctx.damage(id, Vec3::new(x, 0.3, 0.15), Vec3::NEG_Z, 9000.0);
            }
            let left: Vec<ObjectId> = ctx.objects.iter().filter(|(_, o)| o.built.is_some()).map(|(id, _)| id).collect();
            let high = left.iter().filter(|&&id| !ctx.is_lump(id)).count();
            assert_eq!(high, 0, "{high} blocks of the wall and the slab are still up");
            assert!(left.iter().all(|&id| ctx.held_with(id, &HashSet::default()).1), "a lump hangs in the air");
            let falling = ctx.world.bodies().filter(|(_, b)| b.is_dynamic() && b.position.y > 1.0).count();
            assert!(falling > 0, "nothing's coming down");
        });
    }
}
