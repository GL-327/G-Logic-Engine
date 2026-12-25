//! The buildings of a square, each put up out of the kit of fronts (see `outside::fronts`) on its own outline till it's been done as
//! itself; from far off it's a plain block with a roof.

use super::houses_data::HOUSES;
use super::oldswinford::{cross, esso};
use super::SIDE;
use crate::shop::outside::fronts::{self, Known};
use crate::shop::outside::outlines_data::{Outline, OUTLINES};
use crate::shop::outside::works::{Facing, Works};
use glengine::glam::{Vec2, Vec3};
use glengine::render::{Material, MeshData, Surface};

/// What's known of buildings out here that the kit of fronts would otherwise guess at (see `fronts::Known`). Oldswinford's go in here.
pub const KNOWN: &[Known] = &[];

/// A building that's one of a kind, made by a function of its own given its outline, and how it looks from far off if it isn't a block.
pub struct Made {
    pub id: u32,
    pub near: fn(&mut Works, &Outline),
    pub far: Option<fn(&mut MeshData, &Outline)>,
}

const EXTRA: u32 = 20111942;
const MALL: u32 = 20111941;
const MADE: &[Made] = &[
    // the Extra and the mall next to it are there already, always and in one piece: these only keep everything else off their ground
    Made { id: EXTRA, near: |_, _| {}, far: Some(|_, _| {}) },
    Made { id: MALL, near: |_, _| {}, far: Some(|_, _| {}) },
    // all of its plot's the shop's, canopy and pumps and all
    Made { id: esso::SHOP, near: |works, _| esso::build(works), far: Some(|far, _| esso::from_afar(far)) },
    Made { id: cross::PUB, near: |works, _| cross::build(works), far: Some(|far, _| cross::from_afar(far)) },
];

fn made(outline: &Outline) -> Option<&'static Made> {
    MADE.iter().find(|made| made.id == outline.id)
}

/// All the buildings there are, those of the streets round the shop as well.
pub fn everything() -> impl Iterator<Item = &'static Outline> {
    HOUSES.iter().chain(OUTLINES.iter())
}

/// Every building there is out here.
#[cfg(test)]
pub fn all() -> impl Iterator<Item = &'static Outline> {
    HOUSES.iter()
}

/// Which square a building's in: all of it's in the one its middle is.
fn square_of(outline: &Outline) -> (i32, i32) {
    let (low, high) = outline.ring.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), &p| (low.min(p.into()), high.max(p.into())));
    let middle = (low + high) * 0.5 / SIDE;
    (middle.x.floor() as i32, middle.y.floor() as i32)
}

fn within(square: (i32, i32)) -> impl Iterator<Item = &'static Outline> {
    HOUSES.iter().filter(move |outline| square_of(outline) == square)
}

pub fn raise(works: &mut Works, outline: &Outline) {
    made(outline).map_or(fronts::raise as fn(&mut Works, &Outline), |made| made.near)(works, outline);
}

pub fn build(works: &mut Works, square: (i32, i32)) {
    within(square).for_each(|outline| raise(works, outline));
}

pub fn from_afar(far: &mut MeshData, square: (i32, i32)) {
    within(square).for_each(|outline| made(outline).and_then(|made| made.far).unwrap_or(block)(far, outline));
}

/// What a building comes to from a street or two away: its walls, and a roof with a ridge along the longer way of it.
fn block(far: &mut MeshData, outline: &Outline) {
    let (wall, tiles) = fronts::colours(outline);
    let foot = outline.ring.iter().map(|&(x, z)| crate::shop::outside::ground::surface(x, z)).fold(f32::MAX, f32::min) - 0.3;
    let base = outline.ring[..outline.fronts.max(1)].iter().map(|&(x, z)| crate::shop::outside::ground::surface(x, z)).fold(f32::MIN, f32::max);
    let (eaves, rise) = (base + outline.eaves, (outline.top - outline.eaves).clamp(0.0, 4.5));
    let ring: Vec<Vec2> = outline.ring.iter().map(|&p| p.into()).collect();
    let up = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let middle = ring.iter().sum::<Vec2>() / ring.len() as f32;
    let plain = Material { surface: Surface::Plain, ..wall.material() };
    let plain = if matches!(wall, Facing::Brick(_)) { Material { color: plain.color * 1.15, ..plain } } else { plain };
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let out = (b - a).perp().normalize_or_zero();
        let out = if out.dot(a + b - 2.0 * middle) < 0.0 { -out } else { out };
        crate::shop::outside::letters::face(far, [up(a, foot), up(b, foot), up(b, eaves), up(a, eaves)], Vec3::new(out.x, 0.0, out.y), plain);
    }
    let roof = Material { surface: Surface::Plain, ..tiles };
    for part in outline.parts {
        let corners: Vec<Vec2> = part.iter().map(|&k| ring[k as usize]).collect();
        if rise < 1.0 || outline.area() > 700.0 {
            far.add_polygon(&level(&corners, eaves), Vec3::Y, roof);
            continue;
        }
        // the ridge runs along its longest side, half as far in from each end as it's wide
        let n = corners.len();
        let along = (0..n).map(|k| corners[(k + 1) % n] - corners[k]).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(Vec2::X).normalize_or(Vec2::X);
        let centre = corners.iter().sum::<Vec2>() / n as f32;
        let reach = |way: Vec2| corners.iter().map(|&p| (p - centre).dot(way).abs()).fold(0.0, f32::max);
        let half = (reach(along) - 0.6 * reach(along.perp())).max(0.0);
        let ridge = |p: Vec2| centre + along * (half * (p - centre).dot(along).signum());
        for k in 0..n {
            let (a, b) = (corners[k], corners[(k + 1) % n]);
            let (p, q) = (ridge(a), ridge(b));
            let points = if p == q { vec![up(a, eaves), up(b, eaves), up(p, eaves + rise)] } else { vec![up(a, eaves), up(b, eaves), up(q, eaves + rise), up(p, eaves + rise)] };
            let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or(Vec3::Y);
            if normal.y < 0.0 {
                let turned: Vec<Vec3> = points.into_iter().rev().collect();
                far.add_polygon(&turned, -normal, roof);
            } else {
                far.add_polygon(&points, normal, roof);
            }
        }
    }
}

/// A flat polygon seen from over it.
fn level(corners: &[Vec2], y: f32) -> Vec<Vec3> {
    let points: Vec<Vec3> = corners.iter().map(|p| Vec3::new(p.x, y, p.y)).collect();
    let up = (2..points.len()).map(|k| (points[k - 1] - points[0]).cross(points[k] - points[0]).y).sum::<f32>();
    if up < 0.0 { points.into_iter().rev().collect() } else { points }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::outside::walls::inside;

    #[test]
    fn no_building_stands_in_another() {
        let all: Vec<&Outline> = HOUSES.iter().chain(OUTLINES.iter()).collect();
        let mut wrong = Vec::new();
        for (k, a) in all.iter().enumerate().take(HOUSES.len()) {
            for b in &all[k + 1..] {
                for (a, b) in [(a, b), (b, a)] {
                    for part in a.parts {
                        let middle = part.iter().map(|&k| Vec2::from(a.ring[k as usize])).sum::<Vec2>() / part.len() as f32;
                        if inside(b.ring, middle.into()) {
                            wrong.push(format!("{} is in {} at {middle}", a.id, b.id));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
