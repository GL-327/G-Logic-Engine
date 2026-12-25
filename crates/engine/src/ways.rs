//! Where people can walk, and the way from one place to another: a grid laid over a floor, each square of it free if someone
//! could stand there, found from what the physics world has standing there now.

use crate::context::{Context, ObjectId};
use glam::{IVec2, Vec2, Vec3};
use glengine_physics::{BodyKind, Shape};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The side of a square, m, half the width of someone at the shoulders with a bit over, and how high off the floor what stands
/// in their way starts and ends.
const CELL: f32 = 0.25;
const HALF: f32 = 0.27;
const SHIN: f32 = 0.22;
const HEAD: f32 = 1.7;
/// Lighter than this it's shoved aside, kg: a full trolley is, and a car isn't.
const LIGHT: f32 = 60.0;
/// Ways are kept this many squares off what's in the way where there's room to.
const CLEAR: u8 = 3;

pub struct Ground {
    low: Vec2,
    floor: f32,
    size: IVec2,
    /// How many squares off the nearest that isn't free each is, up to `CLEAR`: nought for one that isn't.
    room: Vec<u8>,
    /// Of the search numbered by the first, what each square was reached at the cost of and from where.
    reached: Vec<(u32, u32, u32)>,
    searches: u32,
}

impl Ground {
    /// The floor at height `floor` between two corners, as it was at the end of the world's last step.
    pub fn new(ctx: &Context, low: Vec2, high: Vec2, floor: f32) -> Ground {
        let size = ((high - low) / CELL).ceil().as_ivec2();
        let count = (size.x * size.y) as usize;
        let mut ground = Ground { low, floor, size, room: vec![0; count], reached: vec![(0, 0, 0); count], searches: 0 };
        ground.look(ctx, IVec2::ZERO, size);
        ground
    }

    fn cell(&self, at: Vec3) -> IVec2 {
        ((Vec2::new(at.x, at.z) - self.low) / CELL).floor().as_ivec2()
    }

    fn middle(&self, cell: IVec2) -> Vec3 {
        let at = self.low + (cell.as_vec2() + 0.5) * CELL;
        Vec3::new(at.x, self.floor, at.y)
    }

    fn index(&self, cell: IVec2) -> Option<usize> {
        (cell.cmpge(IVec2::ZERO).all() && cell.cmplt(self.size).all()).then_some((cell.y * self.size.x + cell.x) as usize)
    }

    fn room_at(&self, cell: IVec2) -> u8 {
        self.index(cell).map_or(0, |i| self.room[i])
    }

    /// Whether someone could stand at `at`.
    pub fn free(&self, at: Vec3) -> bool {
        self.room_at(self.cell(at)) > 0
    }

    /// Looks again at what stands within `reach` of `at`, for when things have been knocked about there.
    pub fn look_near(&mut self, ctx: &Context, at: Vec3, reach: f32) {
        let out = IVec2::splat((reach / CELL) as i32 + 1);
        let middle = self.cell(at);
        self.look(ctx, middle - out, middle + out);
    }

    fn look(&mut self, ctx: &Context, low: IVec2, high: IVec2) {
        let (low, high) = (low.max(IVec2::ZERO), high.min(self.size));
        let cells = || (low.y..high.y).flat_map(move |y| (low.x..high.x).map(move |x| IVec2::new(x, y)));
        for cell in cells() {
            let i = self.index(cell).unwrap();
            self.room[i] = if stands(ctx, self.middle(cell)) { CLEAR } else { 0 };
        }
        // how far off each is, spread out a square at a time
        for step in 1..CLEAR {
            for cell in cells() {
                let i = self.index(cell).unwrap();
                if self.room[i] > step && AROUND.iter().any(|&(way, _)| self.room_at(cell + way) == step - 1) {
                    self.room[i] = step;
                }
            }
        }
    }

    /// The nearest place to `at` that someone can stand, within a couple of metres.
    pub fn nearest(&self, at: Vec3) -> Option<Vec3> {
        let middle = self.cell(at);
        let around = (-8..=8).flat_map(|y| (-8..=8).map(move |x| IVec2::new(x, y)));
        let best = around.filter(|&off| self.room_at(middle + off) > 0).min_by_key(|off| off.length_squared())?;
        Some(self.middle(middle + best))
    }

    /// Whether someone can walk straight from one place to another.
    fn straight(&self, from: Vec3, to: Vec3) -> bool {
        let steps = (from.distance(to) / (CELL * 0.6)).ceil().max(1.0);
        (0..=steps as i32).all(|k| self.free(from.lerp(to, k as f32 / steps)))
    }

    /// The way from one place to another, as the corners to turn at, the last of them `to` or as near as can be stood to it.
    pub fn way(&mut self, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        let (from, to) = (self.nearest(from)?, self.nearest(to)?);
        let (start, goal) = (self.cell(from), self.cell(to));
        self.searches += 1;
        let search = self.searches;
        // A*: a square costs 10 straight and 14 across, and more close by things, with what's left as if nothing were in the way
        let left = |c: IVec2| {
            let off = (goal - c).abs();
            (10 * off.max_element() + 4 * off.min_element()) as u32
        };
        let mut open = BinaryHeap::new();
        let first = self.index(start)?;
        self.reached[first] = (search, 0, first as u32);
        open.push(Reverse((left(start), 0, start.x, start.y)));
        while let Some(Reverse((_, cost, x, y))) = open.pop() {
            let cell = IVec2::new(x, y);
            if cell == goal {
                break;
            }
            let here = self.index(cell)?;
            if self.reached[here].1 < cost {
                continue;
            }
            for (way, far) in AROUND {
                let next = cell + way;
                let room = self.room_at(next);
                // not across a corner that's in the way
                if room == 0 || self.room_at(cell + IVec2::new(way.x, 0)) == 0 || self.room_at(cell + IVec2::new(0, way.y)) == 0 {
                    continue;
                }
                let i = self.index(next)?;
                let cost = cost + far + 9 * (CLEAR - room) as u32;
                if self.reached[i].0 != search || cost < self.reached[i].1 {
                    self.reached[i] = (search, cost, here as u32);
                    open.push(Reverse((cost + left(next), cost, next.x, next.y)));
                }
            }
        }
        let end = self.index(goal)?;
        if self.reached[end].0 != search {
            return None;
        }
        let mut cells = vec![to];
        let mut i = end;
        while i != first {
            i = self.reached[i].2 as usize;
            cells.push(self.middle(IVec2::new(i as i32 % self.size.x, i as i32 / self.size.x)));
        }
        cells.reverse();
        // pulled tight: from each corner straight to the furthest that can be walked to
        let mut corners = Vec::new();
        let mut at = 0;
        while at + 1 < cells.len() {
            let next = (at + 1..cells.len()).rev().step_by(2).find(|&k| self.straight(cells[at], cells[k])).unwrap_or(at + 1);
            corners.push(cells[next]);
            at = next;
        }
        if corners.is_empty() {
            corners.push(to);
        }
        Some(corners)
    }
}

/// The squares round one, and what a step to each costs.
const AROUND: [(IVec2, u32); 8] = [
    (IVec2::new(1, 0), 10),
    (IVec2::new(-1, 0), 10),
    (IVec2::new(0, 1), 10),
    (IVec2::new(0, -1), 10),
    (IVec2::new(1, 1), 14),
    (IVec2::new(-1, 1), 14),
    (IVec2::new(1, -1), 14),
    (IVec2::new(-1, -1), 14),
];

/// Whether someone could stand at `at`: a floor under them, and nothing that stays put between their shins and their crown.
/// People don't count, nor what moves by itself, like a door that opens for them.
fn stands(ctx: &Context, at: Vec3) -> bool {
    let floor = ctx.world.raycast_filtered(at + Vec3::Y * 0.6, Vec3::NEG_Y, 1.0, |_, b| b.kind == BodyKind::Static);
    if !floor.is_some_and(|hit| (hit.point.y - at.y).abs() < 0.12) {
        return false;
    }
    let mut free = true;
    ctx.world.query_aabb(at + Vec3::new(-HALF, SHIN, -HALF), at + Vec3::new(HALF, HEAD, HALF), |body| {
        let Some(b) = ctx.world.body(body) else { return };
        // the plane under everything is everywhere
        let stays = !matches!(b.shape, Shape::Plane) && (b.kind == BodyKind::Static || (b.kind == BodyKind::Dynamic && b.mass() > LIGHT));
        free &= !stays || ctx.objects.get(ObjectId::from_bits(b.user_data)).is_some_and(|o| o.bleeds);
    });
    free
}

/// Something that would frighten whoever hears it: a bang, a blow landing on someone or a cry of pain.
#[derive(Clone, Copy, Debug)]
pub struct Scare {
    pub number: u64,
    pub at: Vec3,
    /// Who did it, if anyone's known to have.
    pub by: Option<usize>,
    pub bang: bool,
}

impl Context {
    /// Everything frightening since the one numbered `after`, oldest first.
    pub fn scares(&self, after: u64) -> Vec<Scare> {
        let bang = |kind| matches!(kind, crate::folk::AlarmKind::Bang);
        self.alarms.iter().filter(|a| a.number > after).map(|a| Scare { number: a.number, at: a.at, by: a.by, bang: bang(a.kind) }).collect()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use glengine_physics::Body;
    use glengine_render::Material;

    #[test]
    fn the_way_goes_round_a_wall_and_straight_on_once_its_gone() {
        Context::with_hidden(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let wall = ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.1, 1.0, 3.0))).with_position(Vec3::new(0.0, 1.0, 1.0)), Material::BRICK);
            ctx.step_physics(1e-3);
            let mut ground = Ground::new(ctx, Vec2::splat(-6.0), Vec2::splat(6.0), 0.0);
            let (from, to) = (Vec3::new(-2.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0));
            let long = |way: &[Vec3]| way.iter().fold((0.0, from), |(sum, at), &p| (sum + at.distance(p), p)).0;
            let round = ground.way(from, to).unwrap();
            assert!(long(&round) > 5.0 && long(&round) < 7.5, "{round:?}");
            assert!(round.iter().any(|p| p.z < -2.2), "it goes round the near end: {round:?}");
            ctx.despawn(wall);
            ctx.step_physics(1e-3);
            ground.look_near(ctx, Vec3::ZERO, 5.0);
            assert!(long(&ground.way(from, to).unwrap()) < 4.6);
        });
    }

    #[test]
    fn theres_no_way_out_of_a_shut_room() {
        Context::with_hidden(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            for (x, z, half) in [(2.0, 0.0, Vec3::new(0.1, 1.0, 2.0)), (-2.0, 0.0, Vec3::new(0.1, 1.0, 2.0)), (0.0, 2.0, Vec3::new(2.0, 1.0, 0.1)), (0.0, -2.0, Vec3::new(2.0, 1.0, 0.1))] {
                ctx.spawn(Body::new_static(Shape::cuboid(half)).with_position(Vec3::new(x, 1.0, z)), Material::BRICK);
            }
            ctx.step_physics(1e-3);
            let mut ground = Ground::new(ctx, Vec2::splat(-6.0), Vec2::splat(6.0), 0.0);
            assert!(ground.way(Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0)).is_none());
        });
    }
}
