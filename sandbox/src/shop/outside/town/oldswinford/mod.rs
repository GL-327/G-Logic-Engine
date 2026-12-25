//! Oldswinford, from the crossroads southwards: what's there that's done as itself, each with the ground it stands on and whatever's on
//! that. `TOWN.md` says what of it's known, and `houses` puts them up with everything else in their squares.

#[cfg(test)]
pub mod check;
pub mod cross;
pub mod esso;
pub mod taproom;

use super::ground::lie;
use super::net::{Class, Road};
use crate::shop::outside::scene::Frame;
use crate::shop::outside::streets::Kind;
use crate::shop::outside::works::{Sketch, Works};
use crate::shop::stuff::Stuff;
use glengine::glam::{Vec2, Vec3};
use glengine::render::Material;
use glengine::Kit;

/// Roads of `roads_data` that are laid out here instead, and the ways in there are in place of them.
pub const INSTEAD_OF: [u32; 2] = esso::THROUGH;
pub const WAYS_IN: [Road; 2] = [
    Road { osm: 1002937173, class: Class::Drive, lanes: 1, oneway: true, ends: [None, None], points: &[(64686, 97232, 720), (65170, 97245, 700), (65640, 97270, 700)] },
    Road { osm: 1002937173, class: Class::Drive, lanes: 1, oneway: true, ends: [None, None], points: &[(65760, 100530, 620), (65374, 100681, 640), (64959, 100842, 660)] },
];

/// What the land is, and what's painted on it, each a ring of corners. Of two in one place the later's on top.
pub fn land() -> Vec<(Kind, Vec<Vec2>)> {
    esso::land().into_iter().chain(cross::land()).collect()
}

pub fn painted() -> Vec<(Kind, Vec<Vec2>)> {
    esso::painted().into_iter().chain(cross::painted()).collect()
}

/// Where there's no ground but what a building lays for itself, each of them convex.
pub fn dug() -> Vec<Vec<Vec2>> {
    vec![esso::dug(), cross::dug()]
}

/// The same space as `frame` with its middle set down on the ground at a place in it, along it and out from it.
pub fn on_ground(frame: Frame, (u, w): (f32, f32)) -> Frame {
    let at = frame.at(u, 0.0, w);
    Frame { origin: at.with_y(lie(Vec2::new(at.x, at.z))), ..frame }
}

/// Something upright on a convex outline, all but its underside drawn.
pub fn upright(works: &mut Works, frame: Frame, outline: &[[f32; 2]], v: [f32; 2], material: Material, stuff: Stuff) {
    let round: f32 = (0..outline.len()).map(|k| Vec2::from(outline[k]).perp_dot(outline[(k + 1) % outline.len()].into())).sum();
    // from above it goes round the other way from how it does on the plan
    let ring: Vec<[f32; 2]> = if round > 0.0 { outline.iter().rev().copied().collect() } else { outline.to_vec() };
    let mut s = Sketch::new(frame);
    s.face(&ring.iter().map(|&[u, w]| [u, v[1], w]).collect::<Vec<_>>(), material);
    for (k, a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        s.face(&[[a[0], v[0], a[1]], [b[0], v[0], b[1]], [b[0], v[1], b[1]], [a[0], v[1], a[1]]], material);
    }
    let points: Vec<Vec3> = ring.iter().flat_map(|&[u, w]| [frame.at(u, v[0], w), frame.at(u, v[1], w)]).collect();
    works.convex(&points, s.mesh, stuff);
}

/// Adds a part to a kit: what `draw` draws of it, and the box it's knocked about by.
pub fn part(kit: &mut Kit, low: Vec3, high: Vec3, stuff: Stuff, draw: impl FnOnce(&mut Sketch)) {
    let mut s = Sketch::new(Frame { origin: Vec3::ZERO, along: Vec3::X, out: Vec3::Z });
    draw(&mut s);
    kit.mesh.append(&s.mesh);
    kit.part(low, high, stuff.breaks, stuff.gives, stuff.substance, stuff.density);
}

/// Draws the same on something's front and its back.
pub fn both_ways(s: &mut Sketch, draw: impl Fn(&mut Sketch)) {
    for turn in [1.0f32, -1.0] {
        let mut t = Sketch::new(Frame { origin: s.frame.origin, along: s.frame.along * turn, out: s.frame.out * turn });
        draw(&mut t);
        s.append(t);
    }
}
