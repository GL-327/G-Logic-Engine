//! The town round the shop a square of ground at a time (see `glengine::Square`): its paving, its buildings and what stands in the
//! street. The shop itself is one piece and always there.

use super::ground::surface;
use super::outlines_data::{LAWNS, OUTLINES};
use super::works::Works;
use super::{furniture, landmarks, neighbours, streets, town};
use glengine::glam::{IVec2, Vec2, Vec3, Vec3Swizzles};
use glengine::render::{Material, MeshData, Surface};
use glengine::{Contents, Context, Square};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// How wide they are, m.
const WIDE: f32 = town::SIDE;
/// What's drawn of a square from a good way off leaves out any triangle smaller than this, m², and anything shorter than this, m:
/// they're a dot or less from there.
const SEEN: (f32, f32) = (0.02, 0.7);
/// How big a triangle stands for a lot of small ones, leaves or the curves of a car, m².
const STANDS_FOR: f32 = 0.05;
/// Glass from too far off to see what's behind it.
const DARK_GLASS: Material = Material::new(Vec3::new(0.055, 0.065, 0.075), 0.12, 0.0, Surface::Plain);

/// Which buildings and which pieces of paving are in a square, and the furniture there.
#[derive(Default)]
struct Share {
    buildings: Vec<usize>,
    paving: Vec<usize>,
    lawns: Vec<usize>,
    furniture: Works,
}

fn square_of(at: Vec2) -> (i32, i32) {
    let at = (at / WIDE).floor().as_ivec2();
    (at.x, at.y)
}

fn shares() -> &'static BTreeMap<(i32, i32), Share> {
    static SHARES: OnceLock<BTreeMap<(i32, i32), Share>> = OnceLock::new();
    SHARES.get_or_init(|| {
        let mut shares: BTreeMap<(i32, i32), Share> = BTreeMap::new();
        for (k, outline) in OUTLINES.iter().enumerate() {
            let middle = outline.ring.iter().map(|&p| Vec2::from(p)).sum::<Vec2>() / outline.ring.len() as f32;
            shares.entry(square_of(middle)).or_default().buildings.push(k);
        }
        for (k, outline) in LAWNS.iter().enumerate() {
            let middle = outline.ring.iter().map(|&p| Vec2::from(p)).sum::<Vec2>() / outline.ring.len() as f32;
            shares.entry(square_of(middle)).or_default().lawns.push(k);
        }
        for (k, middle) in streets::middles().enumerate() {
            shares.entry(square_of(middle)).or_default().paving.push(k);
        }
        let mut furniture = furniture::works();
        landmarks::clock(&mut furniture, neighbours::CLOCK);
        for (square, works) in furniture.divided(|at| square_of(at.xz())) {
            shares.entry(square).or_default().furniture = works;
        }
        shares
    })
}

/// What there is of the streets round the shop in a square.
fn near(square: (i32, i32)) -> Works {
    let Some(share) = shares().get(&square) else { return Works::default() };
    let mut works = share.furniture.clone();
    share.paving.iter().for_each(|&piece| streets::lay_piece(&mut works, piece));
    share.lawns.iter().for_each(|&k| streets::lawn(&mut works, &LAWNS[k]));
    for outline in share.buildings.iter().map(|&k| &OUTLINES[k]) {
        streets::beneath(&mut works, outline);
        works.append(neighbours::building(outline));
    }
    works
}

/// All there is in a square, with the ring road's share and Hagley Road's.
fn whole(square: (i32, i32)) -> Works {
    let mut works = near(square);
    if town::on() {
        works.append(town::near(square));
    }
    works
}

/// And how it's drawn from a good way off. How near a square is goes by the box round this, so that's never less than what's solid.
fn from_afar(square: (i32, i32), shift: Vec3) -> MeshData {
    let mut plain = far(&near(square), shift);
    if town::on() {
        plain.append(&town::far(square));
    }
    plain
}

/// The outsides of things without what's too small to see, and dark panes with nothing behind them.
fn far(works: &Works, shift: Vec3) -> MeshData {
    let mut plain = MeshData::default();
    let (things, panes) = works.outdoors();
    for mesh in things {
        let (low, high) = mesh.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        if (high - low).max_element() < SEEN.1 {
            continue;
        }
        let at = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
        let area = |tri: &[u32; 3]| (at(tri[1]) - at(tri[0])).cross(at(tri[2]) - at(tri[0])).length() * 0.5;
        let (mut whole, mut large) = (0.0, 0.0);
        for size in mesh.indices.as_chunks().0.iter().map(area) {
            whole += size;
            large += if size < SEEN.0 { 0.0 } else { size };
        }
        // a tree's all leaves, and would be gone with the small of it: some of them stand for the rest, as much bigger as there are fewer
        let fine = large < 0.7 * whole;
        let mut place = vec![u32::MAX; mesh.vertices.len()];
        let mut owed = 0.0;
        for tri in mesh.indices.as_chunks::<3>().0 {
            let size = area(tri);
            if size >= SEEN.0 {
                for &i in tri {
                    if place[i as usize] == u32::MAX {
                        place[i as usize] = plain.vertices.len() as u32;
                        plain.vertices.push(mesh.vertices[i as usize]);
                    }
                    plain.indices.push(place[i as usize]);
                }
            } else if fine && size > 1e-6 {
                owed += size;
                if owed < STANDS_FOR {
                    continue;
                }
                let (middle, bigger) = ((at(tri[0]) + at(tri[1]) + at(tri[2])) / 3.0, (owed / size).sqrt());
                owed = 0.0;
                for &i in tri {
                    plain.indices.push(plain.vertices.len() as u32);
                    let mut corner = mesh.vertices[i as usize];
                    corner.position = (middle + (at(i) - middle) * bigger).to_array();
                    plain.vertices.push(corner);
                }
            }
        }
    }
    for body in panes {
        let glengine::physics::Shape::Hull(hull) = &body.shape else { continue };
        for face in hull.faces.iter().filter(|face| face.normal.z.abs() > 0.5) {
            let corners: Vec<Vec3> = face.indices.iter().map(|&i| body.to_world(hull.vertices[i as usize])).collect();
            plain.add_polygon(&corners, body.rotation * face.normal, DARK_GLASS);
        }
    }
    plain.vertices.iter_mut().for_each(|v| v.position = (Vec3::from(v.position) + shift).to_array());
    plain
}

/// Every square of every town (see `towns`).
pub fn lay_out(ctx: &mut Context, towns: &[Vec3], at: Vec3) {
    let began = std::time::Instant::now();
    let squares: Vec<Square> = towns
        .iter()
        .flat_map(|&shift| {
            let mut all: Vec<(i32, i32)> = shares().keys().copied().collect();
            if town::on() {
                all.extend(town::squares());
                all.sort();
                all.dedup();
            }
            all.into_iter().map(move |square| {
                let low = IVec2::from(square).as_vec2() * WIDE + shift.xz();
                Square {
                    low,
                    high: low + WIDE,
                    near: Arc::new(move || -> Contents { whole(square).contents(shift) }),
                    far: Arc::new(move || from_afar(square, shift)),
                }
            })
        })
        .collect();
    let (count, towns) = (squares.len(), towns.to_vec());
    let wide = Vec2::new((super::ground::NODES.0 - 1) as f32, (super::ground::NODES.1 - 1) as f32) * super::ground::CELL;
    let height = move |at: Vec2| {
        if town::on() {
            return town::lie(at);
        }
        let from = Vec2::from(super::ground::FIRST);
        let shift = towns.iter().map(|town| town.xz()).find(|&town| { let at = at - town - from; at.cmpge(Vec2::ZERO).all() && at.cmplt(wide).all() });
        let at = at - shift.unwrap_or_default();
        surface(at.x, at.y)
    };
    ctx.lay_out(squares, height, at);
    println!("streets: {count} squares, {:.2} s", began.elapsed().as_secs_f32());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_reaches_no_further_than_its_seen_to_from_afar() {
        // how near one is goes by what's drawn of it from far off, and somebody could be at a wall that wasn't there yet
        const SLACK: f32 = 0.5;
        let mut all: Vec<(i32, i32)> = shares().keys().copied().chain(town::squares()).collect();
        all.sort();
        all.dedup();
        let bounds = |points: &mut dyn Iterator<Item = Vec3>| points.fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        let mut wrong = Vec::new();
        for square in all {
            let mut works = near(square);
            works.append(town::near(square));
            let mut plain = far(&near(square), Vec3::ZERO);
            plain.append(&town::far(square));
            let (low, high) = bounds(&mut plain.vertices.iter().map(|v| Vec3::from(v.position)));
            let (from, to) = bounds(&mut works.solids().iter().flat_map(|body| { let (low, high) = body.aabb(); [low, high] }));
            if from.x < low.x - SLACK || from.z < low.z - SLACK || to.x > high.x + SLACK || to.z > high.z + SLACK {
                wrong.push(format!("{square:?} is solid from {from} to {to} and drawn from {low} to {high}"));
            }
        }
        assert!(wrong.is_empty(), "{} of them: {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
    }

    /// The present town's squares come to some 490 solid things on average. What there is in one at a time is what a step into it costs.
    #[test]
    fn no_square_has_more_in_it_than_can_be_put_in_a_frame() {
        let mut counts: Vec<(usize, (i32, i32))> = town::squares().map(|square| (whole(square).solids().len(), square)).collect();
        counts.sort_by(|a, b| b.cmp(a));
        let all: usize = counts.iter().map(|count| count.0).sum();
        println!("{} squares of {} solid things on average, and the most of all {:?}", counts.len(), all / counts.len(), &counts[..12]);
        assert!(counts[0].0 < 3000, "{:?}", counts[0]);
    }

    /// The shop, the mall, their pavilion and the car park under them are built by hand, and the survey the town's built from has them too.
    #[cfg(windows)]
    #[test]
    fn no_building_of_the_towns_stands_in_what_was_built_by_hand() {
        use crate::shop::outside::walls::inside;
        use glengine::physics::Shape;
        // walls that lean on one another are no fault
        const DEEP: f32 = 0.5;
        Context::with_hidden(|ctx| {
            crate::shop::building(ctx);
            ctx.step_physics(1e-3);
            let mut stood = Vec::new();
            ctx.world.query_aabb(Vec3::splat(-150.0), Vec3::splat(150.0), |handle| stood.extend(ctx.world.body(handle).filter(|body| !matches!(body.shape, Shape::Plane)).map(|body| body.position)));
            assert!(stood.len() > 5000, "only {} things built by hand", stood.len());
            let mut wrong = Vec::new();
            for outline in town::buildings().chain(OUTLINES.iter()) {
                let ring: Vec<Vec2> = outline.ring.iter().map(|&p| p.into()).collect();
                let off = |at: Vec2| (0..ring.len()).map(|k| { let (a, along) = (ring[k], ring[(k + 1) % ring.len()] - ring[k]); at.distance(a + along * ((at - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)) }).fold(f32::MAX, f32::min);
                let within = |at: &&Vec3| { let up = at.y - surface(at.x, at.z); up > 0.2 && up < outline.top && inside(outline.ring, (at.x, at.z)) && off(at.xz()) > DEEP };
                let count = stood.iter().filter(within).count();
                if count == 0 {
                    continue;
                }
                let mut works = Works::default();
                if town::buildings().any(|house| house.id == outline.id) { town::raise(&mut works, outline) } else { works.append(neighbours::building(outline)) }
                if !works.solids().is_empty() {
                    wrong.push(format!("{} stands round {count} things built by hand, as {:?}", outline.id, stood.iter().find(within)));
                }
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
        });
    }

    /// Somebody goes in at the pavilion off the pavement, along the mall, into the shop and out again, and through to the back.
    #[cfg(windows)]
    #[test]
    fn the_shops_doors_can_be_walked_through_with_the_town_there() {
        use crate::shop::outside::scene::Frame;
        use crate::shop::outside::walls::{PAVILION, PAVILION_DOORS};
        use crate::shop::plan::{STAFF_DOORS, WAY_IN, WAY_OUT};
        use glengine::physics::BodyKind;
        Context::with_hidden(|ctx| {
            crate::shop::building(ctx);
            crate::shop::outside::lay_streets(ctx, WAY_IN);
            ctx.bring(WAY_IN, 200.0);
            ctx.step_physics(1e-3);
            let cast = |from: Vec3, to: Vec3| ctx.world.raycast_filtered(from, (to - from).normalize(), from.distance(to), |_, body| body.kind == BodyKind::Static);
            let front = Frame::between(PAVILION[0], PAVILION[1], (62.0, 10.0));
            // down the middle of the opening, and either side past the leaves slid back in it
            let pavilion = [0.25, 0.5, 0.75].map(|share| { let u = PAVILION_DOORS[0] + (PAVILION_DOORS[1] - PAVILION_DOORS[0]) * share; ("the pavilion", front.at(u, 0.0, 4.0), front.at(u, 0.0, -1.5)) });
            let shop = [("the way in", WAY_IN), ("the way out", WAY_OUT)].map(|(name, at)| (name, at + Vec3::X * 2.0, at - Vec3::X * 2.0));
            let back = ("the staff's doors", STAFF_DOORS - Vec3::Z * 1.5, STAFF_DOORS + Vec3::Z * 1.5);
            let mut wrong = Vec::new();
            for (name, from, to) in pavilion.into_iter().chain(shop).chain([back]) {
                let (along, steps) = ((to - from).with_y(0.0).normalize(), (from.distance(to) / 0.1) as usize);
                let side = along.cross(Vec3::Y) * 0.22;
                let mut last: Option<Vec3> = None;
                for k in 0..=steps {
                    let at = from + along * (k as f32 * 0.1);
                    // where they are, or for the first step wherever the ground is
                    let foot = last.map_or(at.y, |last| last.y);
                    let (over, under) = if last.is_some() { (0.6, 0.6) } else { (1.5, 3.0) };
                    let Some(floor) = cast(at.with_y(foot + over), at.with_y(foot - under)) else {
                        wrong.push(format!("{name}: no floor at {at}"));
                        break;
                    };
                    let here = at.with_y(floor.point.y);
                    if let Some(last) = last {
                        if (here.y - last.y).abs() > 0.2 {
                            wrong.push(format!("{name}: a step of {:.2} at {here}", here.y - last.y));
                            break;
                        }
                        let up = [0.3, 1.0, 1.7].into_iter().flat_map(|up| [-side, Vec3::ZERO, side].map(|side| side + Vec3::Y * up));
                        if let Some(hit) = up.into_iter().find_map(|up| cast(last + up, here + up)) {
                            wrong.push(format!("{name}: a wall at {}", hit.point));
                            break;
                        }
                    }
                    last = Some(here);
                }
            }
            assert!(wrong.is_empty(), "{wrong:#?}");
        });
    }
}
