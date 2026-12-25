//! What's written up on the building's outside: the shop's name in raised lit letters where the photographs show it, the Subway,
//! the red opening-hours banner, and the Crown Centre's navy panel over the pavilion.

use super::letters::{self, Line};
use super::posters::{Poster, Posters};
use super::scene::{Frame, Scene};
use super::walls::{PAVILION, PAVILION_DOORS};
use glengine::glam::{Vec2, Vec3};
use glengine::render::{Material, MeshData, Surface};

const CREAM_LETTERS: Material = Material::new(Vec3::new(0.72, 0.69, 0.57), 0.6, 0.0, Surface::Plain);
const DARK_JOINT: Material = Material::new(Vec3::new(0.004, 0.007, 0.015), 0.6, 0.0, Surface::Plain);
const WHITE: Material = Material::new(Vec3::new(0.8, 0.8, 0.79), 0.5, 0.0, Surface::Plain);
const RED_BOARD: Material = Material::new(Vec3::new(0.52, 0.035, 0.045), 0.5, 0.0, Surface::Plain);

/// Which way is right for someone looking at a face whose normal is `out`.
fn right_of(out: Vec3) -> Vec3 {
    Vec3::Y.cross(out)
}

/// "TESCO extra" with its baseline's middle at `at`, standing off a wall whose normal is `out`.
fn tesco(s: &mut Scene, at: Vec3, out: Vec3, height: f32) {
    let right = right_of(out);
    let mut mesh = MeshData::default();
    letters::tesco_extra(&mut mesh, at - right * 0.5 * letters::EXTRA_WIDE * height, right, height, 1.0);
    s.draw(at, &mesh);
}

pub fn build(s: &mut Scene, posters: &Posters) {
    // the corner tower: the big sign along the top of the stone on Bath Road, the opening hours on Crown Lane (photographs 40 and 65)
    tesco(s, Vec3::new(-38.0, 2.1, -45.0 + 2.0 + 0.5 * letters::EXTRA_WIDE * 1.24), Vec3::NEG_X, 1.24);
    hours(s, Vec3::new(-31.6, 0.0, -45.0), Vec3::NEG_Z);
    // the second stone tower, over its window on the south side (photograph 31)
    tesco(s, Vec3::new(-33.9, 7.86, 43.0), Vec3::Z, 0.66);

    // the Subway building: the shop's sign between the storeys, from its first window on Crown Lane on, and Subway's own on the corner
    let long = Frame::between((49.0, -38.3), (70.4, -37.2), (62.0, -29.0));
    let length = Frame::length((49.0, -38.3), (70.4, -37.2));
    tesco(s, long.at(length - 1.35 - 0.5 * letters::EXTRA_WIDE * 0.62, 3.6, 0.0), long.out, 0.62);
    let corner = Frame::between((70.4, -37.2), (76.4, -29.9), (62.0, -29.0));
    let mut mesh = MeshData::default();
    let at = corner.at(0.5 * Frame::length((70.4, -37.2), (76.4, -29.9)), 3.5, 0.0);
    letters::subway(&mut mesh, at, right_of(corner.out), 0.56);
    // the posters inside its windows, over the glass's upper half, and OPEN lit up under one of them
    for (f, u, v, size, poster, lit) in [
        (corner, 6.82, 2.72, Vec2::new(2.2, 0.8), Poster::Onions, 0.12),
        (corner, 2.92, 2.72, Vec2::new(2.2, 0.8), Poster::Tomatoes, 0.12),
        (corner, 3.2, 1.75, Vec2::new(0.9, 0.5), Poster::Open, 0.8),
        (long, length - 2.52, 2.0, Vec2::new(2.2, 2.3), Poster::Tomatoes, 0.12),
    ] {
        posters.hang(&mut mesh, poster, f.at(u, v, -0.24), f.out, size, lit);
    }
    s.draw(at, &mesh);

    // the pavilion: the Crown Centre's name on the navy board over its doors, and the shop's lit behind the glass above that
    let front = Frame::between(PAVILION[0], PAVILION[1], (62.0, 10.0));
    let right = right_of(front.out);
    let middle = 0.5 * (PAVILION_DOORS[0] + PAVILION_DOORS[1]);
    let mut board = MeshData::default();
    let at = |v: f32| front.at(middle, v, 0.05);
    letters::crown(&mut board, ".THE.", at(3.78), right, 0.17, 0.2, CREAM_LETTERS);
    letters::crown(&mut board, "CROWN CENTRE", at(3.24), right, 0.38, 0.38, CREAM_LETTERS);
    // three words with a dot between each and the next, as high as the middle of them
    let wide = |text: &str| letters::width(text, 0.135);
    let words = ["TOWN HALL", "LIBRARY", "SHOPPING"];
    let mut from = -0.5 * (words.iter().map(|w| wide(w)).sum::<f32>() + 0.28);
    for (k, word) in words.into_iter().enumerate() {
        letters::letters(&mut board, word, Line { depth: 0.012, weight: 0.17, ..Line::facing(at(2.92) + right * from, right, 0.135) }, CREAM_LETTERS);
        from += wide(word) + 0.14;
        if k < 2 {
            letters::crown(&mut board, ".", at(2.92) + right * (from - 0.07), right, 0.17, 0.0, CREAM_LETTERS);
        }
    }
    // the joints in it
    for u in [-1.45, 1.45] {
        letters::strip(&mut board, (front.at(middle + u, 2.75, 0.05), front.at(middle + u, 4.05, 0.05)), 0.008, front.along, front.out, 0.001, DARK_JOINT);
    }
    // when it's all open on the left of the doors, and where everything is on the right
    let side = 0.5 * (PAVILION_DOORS[1] - PAVILION_DOORS[0]) + 0.75;
    posters.hang(&mut board, Poster::Times, front.at(middle + side, 1.4, 0.054), front.out, Vec2::new(1.42, 2.6), 0.0);
    posters.hang(&mut board, Poster::Map, front.at(middle - side, 1.4, 0.054), front.out, Vec2::new(1.42, 2.6), 0.0);
    s.draw(at(3.0), &board);
    tesco(s, front.at(middle, 4.42, -1.2), front.out, 0.4);
}

/// The opening hours: two slanted red ribbons, "Open" on the short one over the hours on the long one, whose lower corner sweeps round.
fn hours(s: &mut Scene, left: Vec3, out: Vec3) {
    let right = right_of(out);
    let mut mesh = MeshData::default();
    let place = |x: f32, y: f32| left + right * x + Vec3::Y * y + out * 0.012;
    let upper = [(0.55, 2.0), (0.0, 2.0), (0.62, 2.78), (2.35, 2.78), (2.02, 2.34), (1.75, 2.0)];
    let lower = [(0.0, 1.4), (0.42, 2.08), (0.7, 2.42), (5.2, 2.42), (4.6, 1.83), (4.3, 1.62), (4.0, 1.49), (3.6, 1.41), (3.1, 1.4)];
    for ribbon in [&upper[..], &lower] {
        let mut points: Vec<Vec3> = ribbon.iter().map(|&(x, y)| place(x, y)).collect();
        if (points[1] - points[0]).cross(points[2] - points[0]).dot(out) < 0.0 {
            points.reverse();
        }
        mesh.add_polygon(&points, out, RED_BOARD);
    }
    for (text, x, y, tall) in [("Open", 0.62, 2.46, 0.24), ("Mon to Sat 6am to Midnight,", 0.72, 2.02, 0.19), ("Sun 10am to 4pm", 0.72, 1.63, 0.19)] {
        letters::letters(&mut mesh, text, Line { depth: 0.004, weight: 0.17, ..Line::facing(place(x, y), right, tall) }, WHITE);
    }
    s.draw(left, &mesh);
}
