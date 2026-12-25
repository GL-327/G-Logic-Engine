//! Shelving full of goods that costs next to nothing until something touches it.
//!
//! A bay nobody has disturbed is one drawing, shared with every other bay stocked the same, and one solid box. Whatever comes at
//! it fast lets out the goods in its way just before it gets there: they become bodies like any others, and the bay is drawn
//! and is solid without them. So the solver only ever meets the goods that move, and they're hit by what really hit them.

use crate::ballistics::Substance;
use crate::built::{Gives, Part};
use crate::context::{Context, Destructible, Failure, Grain, ObjectId};
use crate::parting::extract;
use crate::workshop::{soon, Later};
use glam::{Mat4, Quat, Vec3};
use glengine_physics::{Body, BodyHandle, HashMap, Shape};
use glengine_render::{DrawItem, Material, MeshData, MeshId, Renderer, Surface, Vertex};
use rayon::prelude::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What comes out of a pack that's burst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filling {
    Solid,
    /// Something that splashes and runs, its colour, and how much there is in litres.
    Liquid(Vec3, f32),
    /// Flour, sugar, cereal.
    Powder(Vec3),
}

/// One kind of thing that stands on shelves.
pub struct Goods {
    pub name: String,
    pub shape: Shape,
    /// Half its size each way as it stands.
    pub half: Vec3,
    /// How far its origin, the middle of its weight, is over what it stands on. A bottle's is lower than its middle.
    pub foot: f32,
    /// kg
    pub mass: f32,
    /// How it looks off the shelf, on it, and from across the shop (see `packaging`).
    pub looks: [MeshData; 3],
    pub filling: Filling,
    /// The blow that bursts it, N·s.
    pub bursts_at: f32,
    /// Glass goes to pieces when it bursts.
    pub glass: bool,
    pub substance: Substance,
}

impl Goods {
    /// The corners of the box it fills with its origin at `at`.
    fn fills(&self, at: Vec3) -> (Vec3, Vec3) {
        let low = at - Vec3::new(self.half.x, self.foot, self.half.z);
        (low, low + self.half * 2.0)
    }
}

/// A place on a shelf with something in it, in the bay's own space: x across it, y up from the floor, z out from its back.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    /// Which of the context's goods.
    pub goods: usize,
    pub at: Vec3,
    /// About y.
    pub turn: f32,
    /// Whether there's nothing in front of it, so it's seen from across the shop.
    pub front: bool,
}

/// How a bay is fitted out and stocked. Bays with the same `key` must be the same: they're drawn with the same meshes.
#[derive(Clone)]
pub struct Bay {
    pub key: u64,
    /// Width, height and depth.
    pub size: Vec3,
    /// The bay with nothing on it, close to and from across the shop.
    pub frame: [Arc<MeshData>; 2],
    /// What of the frame is solid: the middle of each board and half its size.
    pub boards: Arc<Vec<(Vec3, Vec3)>>,
    pub slots: Arc<Vec<Slot>>,
}

/// A bay as it's drawn, close to and from across the shop, and where in it each slot's triangles begin.
type Stocked = [(MeshData, Vec<usize>); 2];

struct Rack {
    bay: Bay,
    place: Mat4,
    turn: Quat,
    at: Vec3,
    low: Vec3,
    high: Vec3,
    /// Which slots are empty; nothing here until the first of them is.
    gone: Vec<bool>,
    /// One box while nothing's been disturbed.
    whole: Option<ObjectId>,
    boards: Vec<ObjectId>,
    /// What's left on the shelves, as boxes round goods that stand together, with how high up the shelf is.
    /// On which shelf, the box it's in and what's there for it.
    stacks: Vec<(i32, (Vec3, Vec3), ObjectId)>,
    /// Close to and from across the shop: shared until it's been disturbed.
    meshes: [MeshId; 2],
    own: bool,
    /// Where each slot's triangles begin in its own meshes, and where the last one's end. The frame's are before them.
    laid: [Vec<usize>; 2],
    /// Drawn before the last of it went.
    stale: bool,
    /// The slots that have been emptied since.
    emptied: Vec<usize>,
    /// Meshes of its own, being made of what was still there when they were begun.
    making: Option<Later<Stocked>>,
}

#[derive(Default)]
pub(crate) struct Racks {
    pub goods: Vec<Arc<Goods>>,
    racks: Vec<Rack>,
    /// Round all of them.
    low: Vec3,
    high: Vec3,
    /// What's come off shelves and is still about, oldest first.
    loose: std::collections::VecDeque<ObjectId>,
    /// The goods burst since anyone last asked (see `Context::take_spoiled`).
    spoiled: Vec<usize>,
    /// Which shelves of which bays have come down since the last step.
    fallen: Vec<(u32, i32)>,
}

/// Shelving's sheet steel under a millimetre thick, folded at the edges. The blow (N·s) that dents it is an estimate, a bit more
/// than a kick; with `stiffness` a car walks through it and a shoulder leaves a hollow.
const SHELVING: Destructible = Destructible { inner: Material::STEEL, toughness: 60.0, failure: Failure::Dent { stiffness: 1200.0, max_depth: 0.3 }, min_volume: 0.0, strength: 0.0, grain: Grain::None };

/// From this far off a bay is drawn from across the shop, m, and from this far not at all: whatever shop it's in is drawn plain by
/// then (see `squares`), with nothing to be seen through its windows.
const FAR: f32 = 11.0;
const GONE: f32 = 175.0;
/// How fast something has to be coming, m/s, and with how much behind it, N·s, for goods to be let out of its way. Slower than this
/// it leans on them, and they and the shelf hold.
const COMING: f32 = 1.7;
const BEHIND: f32 = 0.9;
/// The most goods let out in a step, and by one blast. The rest stay put: past this nobody could tell, and the solver could.
const MOST_A_STEP: usize = 140;
const MOST_A_BLAST: usize = 420;
/// Loose goods kept about before the oldest that have come to rest are cleared away.
const MOST_LOOSE: usize = 1600;
/// Goods this near each other on a shelf are one stack, m.
const TOGETHER: f32 = 0.05;

fn placed(mesh: &mut MeshData, part: &MeshData, place: Mat4, turn: Quat) {
    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend(part.vertices.iter().map(|v| Vertex { position: place.transform_point3(Vec3::from(v.position)).to_array(), normal: (turn * Vec3::from(v.normal)).to_array(), ..*v }));
    mesh.indices.extend(part.indices.iter().map(|i| base + i));
}

/// A bay as it's drawn with whatever's still on it, close to or from across the shop, and where each slot's triangles begin.
fn stocked(goods: &[Arc<Goods>], bay: &Bay, gone: &[bool], far: bool) -> (MeshData, Vec<usize>) {
    let mut mesh = (*bay.frame[far as usize]).clone();
    let mut laid = Vec::with_capacity(bay.slots.len() + 1);
    for (k, slot) in bay.slots.iter().enumerate() {
        laid.push(mesh.indices.len());
        // with something gone from in front, the one behind it shows
        let shows = !far || slot.front || !gone.is_empty();
        if shows && !gone.get(k).copied().unwrap_or(false) {
            let turn = Quat::from_rotation_y(slot.turn);
            placed(&mut mesh, &goods[slot.goods].looks[1 + far as usize], Mat4::from_rotation_translation(turn, slot.at), turn);
        }
    }
    laid.push(mesh.indices.len());
    (mesh, laid)
}

impl Racks {
    pub(crate) fn draw(&self, eye: Vec3, items: &mut Vec<DrawItem>) {
        for rack in &self.racks {
            // from behind there's only its back, which is against a wall or another bay
            let out = (rack.turn * Vec3::Z).dot(eye - rack.at);
            if out < 0.0 && eye.y < rack.high.y {
                continue;
            }
            let away = eye.distance_squared(eye.clamp(rack.low, rack.high));
            if away > GONE * GONE {
                continue;
            }
            let near = away < FAR * FAR;
            items.push(DrawItem {
                mesh: rack.meshes[!near as usize],
                transform: rack.place,
                detail_origin: Vec3::ZERO,
                anatomy: None,
                crack_front: DrawItem::NO_CRACK,
                skin: glam::Vec4::ZERO,
                hangs: None,
            });
        }
    }

    pub(crate) fn clear(&mut self, renderer: &mut Renderer) {
        for mesh in self.racks.iter().flat_map(|r| r.meshes) {
            renderer.remove_mesh(mesh);
        }
        *self = Racks::default();
    }

    /// A shelf has come down, and what's on it with it.
    pub(crate) fn let_go(&mut self, shelf: (u32, i32)) {
        self.fallen.push(shelf);
    }
}

impl Context {
    /// Adds a kind of goods for shelves to be stocked with, and gives its number.
    pub fn add_goods(&mut self, goods: Goods) -> usize {
        self.racks.goods.push(Arc::new(goods));
        self.racks.goods.len() - 1
    }

    pub fn goods(&self, which: usize) -> Option<&Goods> {
        self.racks.goods.get(which).map(|goods| &**goods)
    }

    /// Stands a bay with the middle of its back at `at`, on the floor, facing `yaw` from +z.
    pub fn add_rack(&mut self, bay: &Bay, at: Vec3, yaw: f32) {
        let turn = Quat::from_rotation_y(yaw);
        let place = Mat4::from_rotation_translation(turn, at);
        let half = bay.size * 0.5;
        let goods = &self.racks.goods;
        let meshes = [false, true].map(|far| self.renderer.create_shared_scenery(bay.key.wrapping_mul(2).wrapping_add(far as u64), || stocked(goods, bay, &[], far).0));
        let middle = at + turn * Vec3::new(0.0, half.y, half.z);
        let reach = (turn * half).abs();
        let index = self.racks.racks.len();
        let whole = self.solid(index, middle, half, turn, Substance::Plastic);
        let racks = &mut self.racks;
        (racks.low, racks.high) = if index == 0 { (middle - reach, middle + reach) } else { (racks.low.min(middle - reach), racks.high.max(middle + reach)) };
        racks.racks.push(Rack {
            bay: bay.clone(),
            place,
            turn,
            at,
            low: middle - reach,
            high: middle + reach,
            gone: Vec::new(),
            whole: Some(whole),
            boards: Vec::new(),
            stacks: Vec::new(),
            meshes,
            own: false,
            laid: [Vec::new(), Vec::new()],
            stale: false,
            emptied: Vec::new(),
            making: None,
        });
    }

    /// A part of a rack that's solid and isn't drawn by itself.
    fn solid(&mut self, rack: usize, at: Vec3, half: Vec3, turn: Quat, substance: Substance) -> ObjectId {
        let id = self.spawn_unseen(Body::new_static(Shape::cuboid(half)).with_position(at).with_rotation(turn).with_friction(0.5), substance);
        let object = self.objects.get_mut(id).unwrap();
        (object.rack, object.destructible) = (Some(rack as u32), Some(SHELVING));
        id
    }

    /// The first goods a line meets on any shelf within `reach`: which rack, which slot, and how far along.
    pub(crate) fn goods_along(&self, from: Vec3, dir: Vec3, reach: f32) -> Option<(usize, usize, f32)> {
        let hit = self.world.raycast(from, dir, reach)?;
        let rack = self.objects.get(self.object_of(hit.body)?)?.rack? as usize;
        let near = self.slots_along(rack, hit.point, dir, 0.7, 0.012);
        near.first().map(|&(slot, far)| (rack, slot, hit.distance + far))
    }

    /// What's in a line's way within `deep` of `at` in one rack, nearest first, counting what it misses by up to `slack`.
    fn slots_along(&self, rack: usize, at: Vec3, dir: Vec3, deep: f32, slack: f32) -> Vec<(usize, f32)> {
        let r = &self.racks.racks[rack];
        let back = r.turn.inverse();
        let (from, way) = (back * (at - r.at), back * dir);
        let mut met: Vec<(usize, f32)> = Vec::new();
        for (k, slot) in r.bay.slots.iter().enumerate().filter(|(k, _)| !r.gone.get(*k).copied().unwrap_or(false)) {
            let (low, high) = self.racks.goods[slot.goods].fills(slot.at);
            let (a, b) = ((low - slack - from) / way, (high + slack - from) / way);
            let (enters, leaves) = (a.min(b).max_element(), a.max(b).min_element());
            if enters <= leaves && leaves >= 0.0 && enters < deep {
                met.push((k, enters.max(0.0)));
            }
        }
        met.sort_by(|a, b| a.1.total_cmp(&b.1));
        met
    }

    /// The first goods a line meets within `reach` that are still on a shelf, and how far along.
    pub fn goods_at(&self, from: Vec3, dir: Vec3, reach: f32) -> Option<(usize, f32)> {
        let (rack, slot, far) = self.goods_along(from, dir, reach)?;
        Some((self.racks.racks[rack].bay.slots[slot].goods, far))
    }

    /// Which goods have been burst since this was last asked.
    pub fn take_spoiled(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.racks.spoiled)
    }

    /// Takes the first goods a line meets off its shelf, as a thing of its own.
    pub fn take_goods(&mut self, from: Vec3, dir: Vec3, reach: f32) -> Option<ObjectId> {
        let (rack, slot, _) = self.goods_along(from, dir, reach)?;
        self.let_out(rack, &[slot]).pop()
    }

    /// Lets out up to `most` of the goods within `radius` of a place, nearest first: for blasts and anything else that moves
    /// everything about it. They're left where they stood, to be pushed like anything else.
    pub fn loosen_goods(&mut self, center: Vec3, radius: f32, most: usize) -> Vec<ObjectId> {
        let bays = self.goods_about(center, radius, most);
        bays.into_iter().flat_map(|(rack, slots)| self.let_out(rack, &slots)).collect()
    }

    /// Up to `most` of the goods within `radius` of a place that are still on their shelves, the nearest, by the bay they're in.
    pub(crate) fn goods_about(&self, center: Vec3, radius: f32, most: usize) -> Vec<(usize, Vec<usize>)> {
        let mut near: Vec<(f32, usize, usize)> = (self.racks.racks.par_iter().enumerate().with_min_len(16))
            .filter(|(_, rack)| center.clamp(rack.low, rack.high).distance(center) <= radius)
            .flat_map_iter(|(i, rack)| {
                let stands = (0..rack.bay.slots.len()).filter(|&k| !rack.gone.get(k).copied().unwrap_or(false));
                stands.map(move |k| (rack.place.transform_point3(rack.bay.slots[k].at).distance(center), i, k)).filter(move |s| s.0 < radius)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(most);
        let mut by_rack: HashMap<usize, Vec<usize>> = HashMap::default();
        for (_, rack, slot) in near {
            by_rack.entry(rack).or_default().push(slot);
        }
        let mut racks: Vec<_> = by_rack.into_iter().collect();
        racks.sort_by_key(|r| r.0);
        racks
    }

    /// Makes goods still on a shelf into things of their own, where they stand.
    pub(crate) fn let_out(&mut self, rack: usize, slots: &[usize]) -> Vec<ObjectId> {
        self.open_up(rack);
        let r = &mut self.racks.racks[rack];
        let (place, turn, bay) = (r.place, r.turn, r.bay.clone());
        let slots: Vec<usize> = slots.iter().copied().filter(|&k| !std::mem::replace(&mut r.gone[k], true)).collect();
        if slots.is_empty() {
            return Vec::new();
        }
        r.stale = true;
        r.emptied.extend(&slots);
        let mut shelves: Vec<i32> = Vec::new();
        let mut out = Vec::with_capacity(slots.len());
        for k in slots {
            let slot = bay.slots[k];
            shelves.push(self.shelf_of(&slot));
            let goods = &self.racks.goods[slot.goods];
            let volume = match &goods.shape {
                Shape::Hull(hull) => hull.volume(),
                Shape::Sphere { radius } => 4.189 * radius.powi(3),
                Shape::Plane => 1.0,
            };
            let mut body = Body::new_dynamic(goods.shape.clone(), goods.mass / volume.max(1e-9)).with_position(place.transform_point3(slot.at)).with_rotation(turn * Quat::from_rotation_y(slot.turn)).with_friction(0.45);
            // packs give a little and rock to a stop, they don't ring like stones
            (body.linear_damping, body.angular_damping) = (0.05, 0.6);
            let (key, substance) = (0x600D_5000_0000 + slot.goods as u64, goods.substance);
            let look = &self.racks.goods[slot.goods].looks[0];
            let mesh = self.renderer.create_shared_mesh(key, || look.clone());
            let id = self.spawn_with_mesh_id(body, mesh, Material::new(Vec3::splat(0.6), 0.6, 0.0, Surface::Plain));
            let object = self.objects.get_mut(id).unwrap();
            object.goods = Some(slot.goods as u32);
            object.substance = Some(substance);
            self.racks.loose.push_back(id);
            out.push(id);
        }
        shelves.sort_unstable();
        shelves.dedup();
        self.restack(rack, &shelves);
        out
    }

    /// Which shelf something stands on, by how high its bottom is, in steps of 2 cm.
    fn shelf_of(&self, slot: &Slot) -> i32 {
        ((slot.at.y - self.racks.goods[slot.goods].foot) * 50.0).round() as i32
    }

    /// Swaps a bay's one box for its boards and a box round what stands on each of them.
    fn open_up(&mut self, rack: usize) {
        let r = &mut self.racks.racks[rack];
        let Some(whole) = r.whole.take() else { return };
        r.gone = vec![false; r.bay.slots.len()];
        let (place, turn, bay) = (r.place, r.turn, r.bay.clone());
        self.despawn(whole);
        // sheet a millimetre thick, whatever it's drawn as: a bullet hardly notices it
        let boards = bay.boards.iter().map(|&(at, half)| self.solid(rack, place.transform_point3(at), half, turn, Substance::Soft)).collect();
        self.racks.racks[rack].boards = boards;
        let mut shelves: Vec<i32> = bay.slots.iter().map(|slot| self.shelf_of(slot)).collect();
        shelves.sort_unstable();
        shelves.dedup();
        self.restack(rack, &shelves);
    }

    /// Works out the boxes round what's left standing on some of a bay's shelves.
    fn restack(&mut self, rack: usize, shelves: &[i32]) {
        let r = &mut self.racks.racks[rack];
        let (mut old, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut r.stacks).into_iter().partition(|s| shelves.contains(&s.0));
        r.stacks = kept;
        let r = &self.racks.racks[rack];
        let (place, turn) = (r.place, r.turn);
        let (gone, mut left): (Vec<_>, Vec<_>) = (r.bay.slots.iter().zip(&r.gone))
            .map(|(slot, gone)| (*gone, (self.shelf_of(slot), self.racks.goods[slot.goods].fills(slot.at))))
            .filter(|(_, (shelf, _))| shelves.contains(shelf))
            .map(|(gone, (shelf, (low, high)))| (gone, (shelf, low, high)))
            .partition(|s| s.0);
        // What's been let out may still be where it stood. Boxed in with the rest of them it was inside something solid, and
        // was pushed about in there for as long as anyone played.
        let empty = |shelf: i32, low: Vec3, high: Vec3| !gone.iter().any(|(_, g)| g.0 == shelf && (g.1 + 0.002).cmplt(high).all() && (g.2 - 0.002).cmpgt(low).all());
        // the same height too, or a tall one would leave a ledge in the air over a short one
        let joined = |a: &(i32, Vec3, Vec3), b: &(i32, Vec3, Vec3)| {
            let (low, high) = (a.1.min(b.1), a.2.max(b.2));
            (a.0 == b.0 && (a.2.y - b.2.y).abs() < 0.06 && empty(a.0, low, high)).then_some((a.0, low, high))
        };
        // along each row of them, then a row with the one behind it where they're as long as each other
        left.sort_by(|(_, a), (_, b)| a.0.cmp(&b.0).then(a.1.z.total_cmp(&b.1.z)).then(a.1.x.total_cmp(&b.1.x)));
        let mut rows: Vec<(i32, Vec3, Vec3)> = Vec::new();
        for (_, one) in left {
            let on = rows.last().filter(|last| (one.1.z - last.1.z).abs() < TOGETHER && one.1.x < last.2.x + TOGETHER && one.1.x > last.1.x).and_then(|last| joined(last, &one));
            match on {
                Some(row) => *rows.last_mut().unwrap() = row,
                None => rows.push(one),
            }
        }
        let mut stacks: Vec<(i32, Vec3, Vec3)> = Vec::new();
        for row in rows {
            let level = |s: &(i32, Vec3, Vec3)| (s.1.x - row.1.x).abs() < TOGETHER && (s.2.x - row.2.x).abs() < TOGETHER && row.1.z < s.2.z + TOGETHER;
            match stacks.iter_mut().find_map(|s| level(s).then(|| joined(s, &row)).flatten().map(|on| (s, on))) {
                Some((stack, on)) => *stack = on,
                None => stacks.push(row),
            }
        }
        // most of them are as they were: taking a solid out has the world look at everything that rested on it
        stacks.retain(|&(shelf, low, high)| {
            let same = old.iter().position(|(s, (l, h), _)| *s == shelf && l.abs_diff_eq(low, 1e-4) && h.abs_diff_eq(high, 1e-4));
            if let Some(k) = same {
                self.racks.racks[rack].stacks.push(old.swap_remove(k));
            }
            same.is_none()
        });
        for (_, _, id) in old {
            self.despawn(id);
        }
        for (shelf, low, high) in stacks {
            let id = self.solid(rack, place.transform_point3((low + high) * 0.5), (high - low) * 0.5, turn, Substance::Plastic);
            self.racks.racks[rack].stacks.push((shelf, (low, high), id));
        }
    }
}

/// A blow of `impact` N·s on a bay of shelving. More than its sheet takes breaks it up into its boards, each fixed to what it was
/// and drawn as its part of the frame, to be dented, torn or let fall like any other. What's near where it landed is let out.
/// Whether that's what it did.
pub(crate) fn struck(ctx: &mut Context, rack: usize, point: Vec3, dir: Vec3, impact: f32, spread: f32) -> bool {
    /// How far from a blow goods are jarred off their shelf, m. An estimate.
    const JARS: f32 = 0.22;
    if impact < SHELVING.toughness {
        return false;
    }
    ctx.open_up(rack);
    let r = &mut ctx.racks.racks[rack];
    let (place, at, turn, bay) = (r.place, r.at, r.turn, r.bay.clone());
    let jarred: Vec<usize> = (0..bay.slots.len()).filter(|&k| !r.gone[k] && place.transform_point3(bay.slots[k].at).distance(point) < JARS).collect();
    let boards = std::mem::take(&mut r.boards);
    if !boards.is_empty() {
        r.bay.frame = [Arc::default(), Arc::default()];
        r.stale = true;
        // each bit of the frame goes with the board it's nearest
        let frame = &bay.frame[0];
        let mut drawn: Vec<Vec<u32>> = vec![Vec::new(); bay.boards.len()];
        for tri in frame.indices.as_chunks::<3>().0 {
            let middle = tri.iter().map(|&i| Vec3::from(frame.vertices[i as usize].position)).sum::<Vec3>() / 3.0;
            let far = |(at, half): &(Vec3, Vec3)| ((middle - *at).abs() - *half).max(Vec3::ZERO).length_squared();
            if let Some(k) = (0..bay.boards.len()).min_by(|&a, &b| far(&bay.boards[a]).total_cmp(&far(&bay.boards[b]))) {
                drawn[k].extend(tri);
            }
        }
        boards.into_iter().for_each(|id| ctx.despawn(id));
        let mut standing = Vec::with_capacity(bay.boards.len());
        for (&(middle, half), drawn) in bay.boards.iter().zip(&drawn) {
            let part = Part { low: middle - half, high: middle + half, drawn: 0..0, breaks: SHELVING, gives: Gives::Through, substance: Substance::Soft, density: 900.0 };
            let id = ctx.stand_part(&part, extract(frame, drawn), at, turn);
            if let Some(built) = ctx.objects.get_mut(id).and_then(|o| o.built.as_mut()) {
                built.shelf = Some((rack as u32, ((middle.y + half.y) * 50.0).round() as i32));
            }
            standing.push(id);
        }
        let far = |id: &ObjectId| ctx.objects.get(*id).and_then(|o| ctx.world.body(o.body?)).map_or(f32::MAX, |body| {
            let (low, high) = body.aabb();
            point.distance(point.clamp(low, high))
        });
        let nearest = standing.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(id) = nearest {
            ctx.damage_area(id, point, dir, impact, spread);
        }
        ctx.unsettle(&standing);
    }
    ctx.let_out(rack, &jarred);
    true
}

/// Lets out whatever a bullet is about to go through in the rack it's met, so it meets the goods themselves. False if there's
/// nothing there but the shelf.
pub(crate) fn shot_at(ctx: &mut Context, rack: usize, at: Vec3, dir: Vec3, width: f32) -> bool {
    let shut = ctx.racks.racks[rack].whole.is_some();
    let met: Vec<usize> = ctx.slots_along(rack, at, dir, 0.6, width * 0.5 + 0.002).into_iter().map(|m| m.0).collect();
    if met.is_empty() && !shut {
        return false;
    }
    ctx.open_up(rack);
    ctx.let_out(rack, &met);
    ctx.world.refresh_rays();
    true
}

/// Lets out what's in the way of anything coming at the shelves this step.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    if ctx.racks.racks.is_empty() {
        return;
    }
    for (rack, shelf) in std::mem::take(&mut ctx.racks.fallen) {
        let bay = ctx.racks.racks[rack as usize].bay.clone();
        // what stands on what stands there too
        let on: Vec<usize> = (0..bay.slots.len()).filter(|&k| (0..3).contains(&(ctx.shelf_of(&bay.slots[k]) - shelf))).collect();
        ctx.let_out(rack as usize, &on);
    }
    let (low, high) = (ctx.racks.low - 0.3, ctx.racks.high + 0.3);
    let coming: Vec<BodyHandle> = (ctx.world.moving().into_iter())
        .filter_map(|h| Some((h, ctx.world.body(h)?)))
        .filter(|(_, b)| b.position.cmpgt(low).all() && b.position.cmplt(high).all())
        .filter(|(_, b)| {
            let fast = b.linear_velocity.length() + b.angular_velocity.length() * b.reach().min(1.0);
            fast > COMING && fast * b.mass() > BEHIND
        })
        .map(|(h, _)| h)
        .collect();
    let world = &ctx.world;
    let (objects, racks) = (&ctx.objects, &ctx.racks);
    /// A slot of `NONE` is a bay to open up, with nothing in it reached yet.
    const NONE: usize = usize::MAX;
    let mut met: Vec<(usize, usize, f32)> = coming
        .par_iter()
        .flat_map_iter(|&handle| {
            let mut met = Vec::new();
            let Some(body) = world.body(handle) else { return met };
            let ahead = dt * 1.6;
            let (lo, hi) = body.aabb();
            let sweep = body.linear_velocity * ahead;
            let margin = 0.02 + body.angular_velocity.length().min(30.0) * body.reach().min(1.0) * ahead * 0.5;
            let (lo, hi) = (lo.min(lo + sweep) - margin, hi.max(hi + sweep) + margin);
            let mut near: Vec<usize> = Vec::new();
            world.query_aabb(lo, hi, |other| {
                let rack = world.body(other).and_then(|b| objects.get(ObjectId::from_bits(b.user_data))).and_then(|o| o.rack);
                near.extend(rack.map(|r| r as usize));
            });
            near.sort_unstable();
            near.dedup();
            for rack in near {
                let r = &racks.racks[rack];
                // its one box stands further out than what's on its upper shelves
                if r.whole.is_some() {
                    met.push((rack, NONE, -1.0));
                }
                for (k, slot) in r.bay.slots.iter().enumerate().filter(|(k, _)| !r.gone.get(*k).copied().unwrap_or(false)) {
                    let (low, high) = racks.goods[slot.goods].fills(slot.at);
                    let (middle, half) = (r.place.transform_point3((low + high) * 0.5), (high - low) * 0.5);
                    if (middle + half.length()).cmplt(lo).any() || (middle - half.length()).cmpgt(hi).any() {
                        continue;
                    }
                    let velocity = body.velocity_at(middle);
                    if velocity.length() < COMING {
                        continue;
                    }
                    // how far the pack is from it at a few moments of the step: from a ball, or out along any of a hull's faces
                    let gap = [0.0, 0.33, 0.66, 1.0].into_iter().fold(f32::MAX, |least, share| {
                        let at = middle - velocity * ahead * share;
                        least.min(match &body.shape {
                            Shape::Sphere { radius } => {
                                let from = r.turn.inverse() * (body.position - at);
                                (from.abs() - half).max(Vec3::ZERO).length() - radius
                            }
                            Shape::Hull(hull) => {
                                let (p, turn) = (body.to_local(at), r.turn.inverse() * body.rotation);
                                hull.faces.iter().map(|f| f.normal.dot(p) - f.offset - (turn * f.normal).abs().dot(half)).fold(f32::MIN, f32::max)
                            }
                            Shape::Plane => f32::MAX,
                        })
                    });
                    if gap < 0.01 {
                        met.push((rack, k, gap));
                    }
                }
            }
            met
        })
        .collect();
    if !met.is_empty() {
        met.sort_by(|a, b| a.2.total_cmp(&b.2));
        met.truncate(MOST_A_STEP);
        met.sort_by_key(|m| (m.0, m.1));
        met.dedup_by_key(|m| (m.0, m.1));
        // A bay's opened into a box for every row of every shelf, and a blast is at a dozen bays in one step. In play what there
        // isn't time for is still coming at the next.
        const OPENING_TAKES: Duration = Duration::from_millis(4);
        let begun = Instant::now();
        for group in met.chunk_by(|a, b| a.0 == b.0) {
            if ctx.can_wait() && begun.elapsed() > OPENING_TAKES {
                break;
            }
            let slots: Vec<usize> = group.iter().map(|m| m.1).filter(|&k| k != NONE).collect();
            ctx.open_up(group[0].0);
            ctx.let_out(group[0].0, &slots);
        }
    }
    while ctx.racks.loose.len() > MOST_LOOSE {
        // the oldest that's lying still; if none of the first few is, it can wait
        let still = (0..ctx.racks.loose.len().min(40)).find(|&k| {
            let body = ctx.objects.get(ctx.racks.loose[k]).and_then(|o| o.body).and_then(|b| ctx.world.body(b));
            body.is_none_or(|b| b.is_sleeping())
        });
        let Some(id) = still.and_then(|k| ctx.racks.loose.remove(k)) else { break };
        ctx.despawn(id);
    }
}

/// Lets out the goods a blast will throw about: as far off as it moves a half-kilo pack at a walking pace.
pub(crate) fn blast(ctx: &mut Context, center: Vec3, charge: f32) {
    ctx.loosen_goods(center, 4.5 * charge.cbrt(), MOST_A_BLAST);
}

/// Draws again the bays that have lost something since they were last drawn. The first time, a bay's given meshes of its own, in
/// play made beside the game, the nearest first: what's come off one lies where it was drawn there, so it isn't seen to wait.
/// After that what's gone is only left out of them.
pub(crate) fn redraw(ctx: &mut Context) {
    const TIME: Duration = Duration::from_millis(2);
    /// Bays being made at once.
    const BAYS: usize = 8;
    let started = Instant::now();
    let (eye, waits) = (ctx.camera.position, ctx.can_wait());
    let (racks, renderer, goods) = (&mut ctx.racks.racks, &mut ctx.renderer, &ctx.racks.goods);
    let give = |rack: &mut Rack, renderer: &mut Renderer, meshes: Stocked| {
        rack.own = true;
        for (k, (mesh, laid)) in meshes.into_iter().enumerate() {
            renderer.remove_mesh(rack.meshes[k]);
            (rack.meshes[k], rack.laid[k]) = (renderer.create_scenery(&mesh), laid);
        }
    };
    let mut whole: Vec<usize> = (0..racks.len()).filter(|&i| racks[i].stale && !racks[i].own).collect();
    whole.sort_by(|&a, &b| racks[a].at.distance_squared(eye).total_cmp(&racks[b].at.distance_squared(eye)));
    if waits {
        let mut making = whole.iter().filter(|&&i| racks[i].making.is_some()).count();
        for &i in &whole {
            let rack = &mut racks[i];
            match rack.making.take().map(Later::take) {
                Some(Ok(meshes)) if started.elapsed() < TIME => {
                    give(rack, renderer, meshes);
                    making -= 1;
                }
                Some(Ok(meshes)) => rack.making = Some(Later::made(meshes)),
                Some(Err(later)) => rack.making = Some(later),
                None if making < BAYS => {
                    // whatever goes from here on is left out of them once they're made
                    rack.emptied.clear();
                    let (goods, bay, gone) = (goods.clone(), rack.bay.clone(), rack.gone.clone());
                    rack.making = Some(soon(move || [false, true].map(|far| stocked(&goods, &bay, &gone, far))));
                    making += 1;
                }
                None => {}
            }
        }
    } else {
        let drawn: Vec<Stocked> = whole.par_iter().map(|&i| [false, true].map(|far| stocked(goods, &racks[i].bay, &racks[i].gone, far))).collect();
        for (&i, meshes) in whole.iter().zip(drawn) {
            racks[i].emptied.clear();
            give(&mut racks[i], renderer, meshes);
        }
    }
    for rack in racks.iter_mut().filter(|rack| rack.stale && rack.own) {
        rack.stale = false;
        rack.emptied.sort_unstable();
        for (mesh, laid) in rack.meshes.into_iter().zip(&rack.laid) {
            if rack.bay.frame[0].indices.is_empty() {
                renderer.blank_triangles(mesh, 0..laid[0]);
            }
            for run in rack.emptied.chunk_by(|a, b| a + 1 == *b) {
                renderer.blank_triangles(mesh, laid[run[0]]..laid[run[run.len() - 1] + 1]);
            }
        }
        rack.emptied.clear();
    }
}

/// A pack that's been hit hard: what was in it comes out.
pub(crate) fn burst(ctx: &mut Context, id: ObjectId, at: Vec3, dir: Vec3) {
    let Some(object) = ctx.objects.get_mut(id) else { return };
    let Some(which) = object.goods.take() else { return };
    ctx.racks.spoiled.push(which as usize);
    let (filling, glass, half, mass) = {
        let goods = &ctx.racks.goods[which as usize];
        (goods.filling, goods.glass, goods.half, goods.mass)
    };
    match filling {
        Filling::Liquid(color, litres) => {
            ctx.gore.dust(at, dir, color, (litres * 0.5).min(0.5));
        }
        Filling::Powder(color) => ctx.gore.dust(at, dir, color, (mass * 0.6).clamp(0.1, 0.8)),
        Filling::Solid => {}
    }
    if !glass {
        return;
    }
    ctx.gore.glass_dust(at, dir, 3.0, 14);
    let Some(body) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).cloned() else { return };
    // as much glass as there is round what was in it
    let shards = Material::new(Vec3::new(0.2, 0.32, 0.22), 0.05, 0.0, Surface::Plain);
    ctx.rubble.crumble(&mut ctx.renderer, &body, shards, crate::rubble::GrainShape::Shard, half.min_element() * 0.7, dir * 1.2);
    ctx.despawn(id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packaging::{carton, Detail};
    use crate::R9MM;

    /// A bay of three shelves of half-kilo boxes, eight across and two deep, facing +z from the origin, on a floor.
    fn shelf(ctx: &mut Context) {
        ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
        let half = Vec3::new(0.07, 0.1, 0.05);
        let goods = ctx.add_goods(Goods {
            name: "box".into(),
            shape: Shape::cuboid(half),
            half,
            foot: half.y,
            mass: 0.5,
            looks: [Detail::Whole, Detail::Shelved, Detail::Far].map(|detail| carton(half, 0, 0.5, detail)),
            filling: Filling::Solid,
            bursts_at: 50.0,
            glass: false,
            substance: Substance::Soft,
        });
        let mut slots = Vec::new();
        let mut boards = vec![(Vec3::new(0.0, 1.0, 0.01), Vec3::new(0.625, 1.0, 0.01))];
        for shelf in 0..3 {
            let y = 0.4 + 0.5 * shelf as f32;
            boards.push((Vec3::new(0.0, y - 0.015, 0.25), Vec3::new(0.62, 0.015, 0.23)));
            for k in 0..8 {
                for row in 0..2 {
                    slots.push(Slot { goods, at: Vec3::new(-0.525 + 0.15 * k as f32, y + half.y, 0.42 - 0.105 * row as f32), turn: 0.0, front: row == 0 });
                }
            }
        }
        let frame = Arc::new(MeshData::cuboid(Vec3::splat(0.1), Material::CONCRETE));
        ctx.add_rack(&Bay { key: 9, size: Vec3::new(1.25, 2.0, 0.5), frame: [frame.clone(), frame], boards: Arc::new(boards), slots: Arc::new(slots) }, Vec3::ZERO, 0.0);
    }

    fn loose(ctx: &Context) -> Vec<Vec3> {
        ctx.objects.iter().filter(|(_, o)| o.goods.is_some()).map(|(_, o)| ctx.world.body(o.body.unwrap()).unwrap().position).collect()
    }

    fn run(ctx: &mut Context, steps: usize) {
        (0..steps).for_each(|_| ctx.step_physics(1.0 / 60.0));
    }

    #[test]
    fn a_shelf_nobody_touches_is_one_solid_thing_and_stays_that_way() {
        Context::with_hidden(|ctx| {
            shelf(ctx);
            run(ctx, 60);
            assert_eq!(ctx.world.body_count(), 2, "the floor and the bay");
            assert!(loose(ctx).is_empty());
        });
    }

    #[test]
    fn leaning_on_a_shelf_leaves_everything_on_it() {
        Context::with_hidden(|ctx| {
            shelf(ctx);
            let slow = Body::new_dynamic(Shape::cuboid(Vec3::splat(0.2)), 1000.0).with_position(Vec3::new(0.0, 0.3, 0.9)).with_velocity(Vec3::NEG_Z * 1.2);
            ctx.spawn(slow, Material::CONCRETE);
            run(ctx, 90);
            assert!(loose(ctx).is_empty(), "{} fell off", loose(ctx).len());
        });
    }

    #[test]
    fn a_ball_knocks_off_what_it_hits_and_leaves_the_rest() {
        Context::with_hidden(|ctx| {
            shelf(ctx);
            let ball = Body::new_dynamic(Shape::sphere(0.06), 7800.0).with_position(Vec3::new(0.0, 1.02, 1.6)).with_velocity(Vec3::new(0.0, 0.8, -9.0));
            ctx.spawn(ball, Material::STEEL);
            run(ctx, 120);
            let out = loose(ctx).len();
            assert!((2..=16).contains(&out), "{out} of 48 let out");
            assert!(loose(ctx).iter().any(|p| p.distance(Vec3::new(p.x, 1.0, 0.4)) > 0.1), "nothing it hit moved");
        });
    }

    #[test]
    fn a_bullet_meets_only_the_goods_in_its_way() {
        Context::with_hidden(|ctx| {
            shelf(ctx);
            ctx.fire(&R9MM, Vec3::new(0.0, 1.0, 3.0), Vec3::NEG_Z, 1.0);
            run(ctx, 60);
            let out = loose(ctx).len();
            assert!((1..=4).contains(&out), "{out} let out by one bullet");
            assert!(ctx.shots[0].legs.len() >= 2, "it went through one or two boxes and the back: {:?}", ctx.shots[0].legs.len());
        });
    }

    #[test]
    fn one_let_out_from_among_the_rest_has_its_place_to_itself() {
        Context::with_hidden(|ctx| {
            shelf(ctx);
            // the fourth along at the front of the middle shelf, with others either side of it and one behind
            let at = Vec3::new(-0.075, 1.0, 0.42);
            assert_eq!(ctx.loosen_goods(at, 0.03, 100).len(), 1);
            let inside: Vec<_> = (ctx.racks.racks[0].stacks.iter())
                .filter_map(|(_, _, id)| ctx.world.body(ctx.objects.get(*id)?.body?))
                .map(|b| b.aabb())
                .filter(|(low, high)| at.cmpgt(*low).all() && at.cmplt(*high).all())
                .collect();
            assert!(inside.is_empty(), "it's inside what's left on the shelf: {inside:?}");
            run(ctx, 120);
            assert!(loose(ctx)[0].distance(at) < 0.01, "it went from {at} to {}", loose(ctx)[0]);
            let body = ctx.objects.iter().find(|(_, o)| o.goods.is_some()).and_then(|(_, o)| ctx.world.body(o.body?)).unwrap();
            assert!(body.is_sleeping(), "it's still awake");
            assert!(ctx.racks.racks[0].stacks.len() < 12, "{} solids for what's left", ctx.racks.racks[0].stacks.len());
        });
    }

    #[test]
    fn goods_let_out_where_they_stand_go_on_standing_there() {
        Context::with_hidden(|ctx| {
            shelf(ctx);
            let out = ctx.loosen_goods(Vec3::new(0.0, 1.0, 0.4), 0.4, 100);
            assert!(out.len() > 5);
            let before = loose(ctx);
            run(ctx, 180);
            for (a, b) in before.iter().zip(loose(ctx)) {
                assert!(a.distance(b) < 0.02, "one at {a} went to {b}");
            }
        });
    }

    #[test]
    fn what_is_taken_off_a_shelf_is_the_first_thing_reached_for() {
        Context::with_hidden(|ctx| {
            shelf(ctx);
            let id = ctx.take_goods(Vec3::new(0.225, 1.0, 1.5), Vec3::NEG_Z, 2.0).unwrap();
            let at = ctx.world.body(ctx.objects.get(id).unwrap().body.unwrap()).unwrap().position;
            assert!(at.distance(Vec3::new(0.225, 1.0, 0.42)) < 0.01, "{at}");
            assert_eq!(loose(ctx).len(), 1);
        });
    }
}
