//! The town round the shop: every building within sight of it and of the High Street, on its real outline. Those anybody would know
//! are in `landmarks`, those on the High Street in `high_street`, and the rest are put up from their height and what's usual there.

use super::fronts;
use super::high_street::{BESIDE, HOUSES, LESSER, WALLS};
use super::landmarks::{self, LANDMARKS};
use super::outlines_data::{Outline, OUTLINES};
use super::shopfronts::{Shop, Style, SHOP};
use super::trades::Trade;
use super::terrace::{self, front, Dress, Face, House, Roof, Row, Tiles, What, BLANK};
use super::windows::{chance, Glazing, Head, Window};
use super::works::{Facing, Works};
use glengine::glam::Vec3;

pub const CLOCK: (f32, f32) = (96.21, -21.84);

/// Everything there is of one building.
pub fn building(outline: &Outline) -> Works {
    let mut works = Works::default();
    match HOUSES.iter().chain(LANDMARKS).find(|house| house.id == outline.id) {
        Some(house) => terrace::raise(&mut works, outline, house),
        // the lesser streets by the High Street have shops the survey of those named, and the rest is the kit's
        None if BESIDE.iter().any(|beside| beside.id == outline.id) || outline.fronts > 0 && outline.area() < 900.0 && trades(outline.ring[0]) => ordinary(&mut works, outline),
        None => fronts::raise(&mut works, outline),
    }
    landmarks::finish(&mut works, outline);
    works
}

/// Whether a building's one of the shops in Lower High Street, Market Street, Coventry Street or Foster Street.
fn trades((x, z): (f32, f32)) -> bool {
    let within = |a: (f32, f32), b: (f32, f32)| x > a.0 && x < b.0 && z > a.1 && z < b.1;
    within((28.0, -132.0), (86.0, -57.0)) || within((86.0, 5.0), (125.0, 112.0)) || within((92.0, -80.0), (165.0, -48.0)) || within((330.0, 140.0), (400.0, 185.0))
}

/// A building there's nothing to say about but its height: which bricks, windows and roof it has go by where it is.
fn ordinary(works: &mut Works, outline: &Outline) {
    let (frame, long) = front(outline, 0);
    let corner = outline.ring[0];
    let pick = |salt: f32, of: usize| (chance(Vec3::new(corner.0, 0.0, corner.1), salt) * of as f32) as usize % of;
    let area = outline.area();
    let shops = outline.fronts > 0 && area < 900.0 && trades(corner);
    // the rest are only seen over the roofs and down the ends of streets
    let fronts = if shops { outline.fronts } else { 0 };
    let eaves = outline.eaves;
    let storeys = (eaves / 3.1).round().clamp(1.0, 5.0) as usize;
    let ground = (eaves / storeys as f32 + 0.4).max(3.5);
    let floors: Vec<f32> = if storeys == 1 { vec![eaves - 0.1, eaves] } else { (0..storeys).map(|k| ground + (eaves - ground) * k as f32 / (storeys - 1) as f32).collect() };
    let known = BESIDE.iter().find(|beside| beside.id == outline.id);
    let wall = known.map_or(WALLS[pick(1.0, WALLS.len())], |known| known.wall);
    let joinery = [0xe9e7df, 0xe9e7df, 0x2b2d30][pick(2.0, 3)];
    let head = [Head::Bricks(0x9a5a40), Head::Splayed(0xd8d0bc), Head::Lintel(0xcfc8b6), Head::Moulded(0xe4dfd0)][pick(3.0, 4)];
    let sides: Vec<f32> = (0..fronts).map(|side| front(outline, side).1).collect();
    // a window over every 2.9 m or so of each side
    let at: Vec<Vec<f32>> = sides
        .iter()
        .map(|&long| {
            let count = if long < 1.6 { 0 } else { (long / 2.9).round().max(1.0) as usize };
            (0..count).map(|k| long * (k as f32 + 0.5) / count as f32).collect()
        })
        .collect();
    let rows: Vec<Vec<Row>> = at
        .iter()
        .map(|at| {
            let sash = |tall: f32| Window { size: (1.05, tall), glazing: Glazing::Sash(1 + pick(4.0, 3), 1 + pick(5.0, 2)), joinery, head, sill: Some(0xaaa392) };
            let over = if storeys == 1 { &[] } else { &floors[..] };
            over.windows(2).map(|floor| Row { up: floor[0] + 0.8, at, what: What::Window(sash((floor[1] - floor[0] - 1.35).clamp(0.9, 1.8))) }).collect()
        })
        .collect();
    // far enough apart in the list that next door to one isn't another of the same
    let turn = 4 * OUTLINES.iter().position(|other| other.id == outline.id).unwrap_or(0);
    let trading: Vec<Vec<Shop>> = sides
        .iter()
        .enumerate()
        .map(|(side, &long)| {
            let known = known.filter(|_| side == 0).map(|known| known.shops);
            let count = if long < 3.0 { 0 } else { known.map_or((long / 7.0).round().max(1.0) as usize, |known| known.len()) };
            // round a corner from one it's another window of that
            let round = side > 0 && sides[side - 1] >= 3.0;
            (0..count)
                .map(|k| {
                    let (name, under, hand, sign, ink, trade) = known.map_or(LESSER[(turn + k + if round { 0 } else { 5 * side }) % LESSER.len()], |known| known[k]);
                    let style = if pick(8.0, 3) == 0 { Style::Timber } else { Style::Glass };
                    let frames = if style == Style::Timber { sign } else { 0x2b2d30 };
                    let door = if (k + pick(9.0, 2)) % 2 == 0 { 0.2 } else { 0.8 };
                    let (trade, way, back) = if round { (Trade::Through, 0.0, 0.0) } else { (trade, SHOP.way, SHOP.back) };
                    Shop { name, under, hand, sign, ink, trade, way, back, deep: 6.0, style, frames, door, head: [ground - 1.0, ground - 0.25], riser: (0.5, Facing::Smooth(frames)), ..SHOP }
                })
                .collect()
        })
        .collect();
    let rise = (outline.top - eaves).clamp(0.0, 4.5);
    let tiles = [Tiles::Slate(0x565b66), Tiles::Clay(0x6a4636), Tiles::Slate(0x5f6470)][pick(10.0, 3)];
    let mut dress = vec![Dress::Band { up: eaves - 0.35, tall: 0.2, proud: 0.07, stone: 0xbfb7a4 }];
    if known.is_some_and(|known| known.gables) {
        let count = (long / 5.5).round().max(1.0) as usize;
        let at = |k: usize| long * k as f32 / count as f32;
        dress.extend((0..count).map(|k| Dress::Gable { u: [at(k) + 0.5, at(k + 1) - 0.5], up: eaves, rise: 2.4, deep: 3.5, facing: wall, tiles, light: (0.8, 1.0) }));
    }
    let plain = [dress[0]];
    let faces: Vec<Face> = (0..fronts).map(|side| Face { side, wall, rows: &rows[side], dress: if side == 0 { &dress } else { &plain }, shops: &trading[side], ..BLANK }).collect();
    let deep = outline.ring.iter().map(|&p| -terrace::within(frame, p)[1]).fold(0.0, f32::max);
    let ends = [[0.0, long]];
    let roof = if area > 700.0 || rise < 1.0 || (storeys == 1 && area > 250.0) {
        Roof::Lead(0.4)
    } else if long < 7.0 && deep > 1.5 * long && pick(11.0, 3) == 0 {
        Roof::Gables { ends: &ends, up: rise.max(0.55 * long), deep, tiles }
    } else {
        Roof::Ridge { deep: deep.min(9.0), up: rise.min(3.0), tiles }
    };
    let stacks = [(1.5, 0.5 * deep.min(9.0), rise.min(3.0) + 1.2)];
    let smokes = area < 400.0 && storeys > 1 && !matches!(roof, Roof::Lead(_));
    // only a front's worth rendering
    let back = match wall {
        Facing::Brick(_) if !shops => wall,
        _ => Facing::Brick(0x7a4636),
    };
    let house = House { id: outline.id, floors: &floors, faces: &faces, back, roof, stacks: if smokes { &stacks } else { &[] } };
    terrace::raise(works, outline, &house);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glengine::physics::{Body, Shape};

    /// How far inside something a point is, m: less than nothing outside it.
    fn depth(body: &Body, at: Vec3) -> f32 {
        let Shape::Hull(hull) = &body.shape else { return f32::MIN };
        let at = body.rotation.inverse() * (at - body.position);
        hull.faces.iter().map(|face| face.offset - face.normal.dot(at)).fold(f32::MAX, f32::min)
    }

    fn boxes(solids: &[Body]) -> Vec<(Vec3, Vec3)> {
        solids.iter().map(Body::aabb).collect()
    }

    #[test]
    fn every_shop_can_be_walked_into_on_its_own_floor() {
        let mut wrong = Vec::new();
        for outline in &OUTLINES {
            let works = building(outline);
            let solids = works.solids();
            let bounds = boxes(&solids);
            let near = |at: Vec3| bounds.iter().zip(&solids).filter(move |((low, high), _)| at.cmpge(*low).all() && at.cmple(*high).all()).map(|(_, body)| body);
            for &(name, outside, inside) in &works.doors {
                // somebody 40 cm across, from their shins to the top of their head, from the pavement to well inside
                for step in 0..=12 {
                    let at = outside.lerp(inside, step as f32 / 12.0);
                    let side = (inside - outside).normalize().cross(Vec3::Y) * 0.2;
                    for up in [0.25, 0.7, 1.2, 1.75] {
                        for across in [-1.0, 0.0, 1.0] {
                            let at = at + Vec3::Y * up + side * across;
                            if let Some(body) = near(at).find(|body| depth(body, at) >= 0.0) {
                                let (low, high) = body.aabb();
                                wrong.push(format!("something from {low} to {high} is in the way into {name:?} (building {}), {step} twelfths in at {at}", outline.id));
                            }
                        }
                    }
                }
                // and a floor under them all the way from the threshold, which is 1.2 m on
                for step in 5..=12 {
                    let at = outside.lerp(inside, step as f32 / 12.0);
                    if at.distance(outside) < 1.21 {
                        continue;
                    }
                    let held = |down: f32| near(at - Vec3::Y * down).any(|body| depth(body, at - Vec3::Y * down) > 0.0);
                    if !held(0.05) {
                        wrong.push(format!("no floor in {name:?} (building {}) at {at}", outline.id));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} things wrong, the first of them {:#?}", wrong.len(), &wrong[..wrong.len().min(20)]);
    }

    #[test]
    fn no_building_stands_in_another_or_in_the_road() {
        // outlines are good to half a metre or so, so it's only what's well inside that counts
        let inside = |ring: &[(f32, f32)], at: (f32, f32)| super::super::walls::inside(ring, at);
        for (k, a) in OUTLINES.iter().enumerate() {
            for b in &OUTLINES[k + 1..] {
                for part in a.parts {
                    let middle = part.iter().map(|&k| a.ring[k as usize]).fold((0.0, 0.0), |sum, p| (sum.0 + p.0 / part.len() as f32, sum.1 + p.1 / part.len() as f32));
                    assert!(!inside(b.ring, middle), "{} is in {}", a.id, b.id);
                }
            }
        }
    }

    #[test]
    fn every_building_in_the_tables_has_its_outline_and_its_faces_are_on_it() {
        let mut wrong = Vec::new();
        for house in HOUSES.iter().chain(LANDMARKS) {
            let outline = OUTLINES.iter().find(|outline| outline.id == house.id).unwrap_or_else(|| panic!("there's no outline for {}", house.id));
            assert!(house.floors.is_sorted(), "{}'s floors aren't one over another", house.id);
            for face in house.faces {
                assert!(face.side < outline.ring.len(), "{} hasn't a side {}", house.id, face.side);
                let long = if face.span[1] > 0.0 { face.span[1].min(front(outline, face.side).1) - face.span[0] } else { front(outline, face.side).1 };
                for row in face.rows {
                    let half = match row.what {
                        What::Window(window) => window.size.0 * 0.5,
                        What::Bay(bay) => bay.wide * 0.5,
                        What::Door { size, .. } | What::Way { size, .. } => size.0 * 0.5,
                    };
                    for &at in row.at {
                        if at - half < -0.05 || at + half > long + 0.05 {
                            wrong.push(format!("{}'s side {} is {long:.1} long and has something {:.1} wide at {at}", house.id, face.side, 2.0 * half));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
