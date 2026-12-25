//! What's seen past the ground that's stood on: the land going on level with its edge, and the hills round the horizon.
//! Drawn only.

use super::ground::{height, CELL, FIRST, NODES};
use glengine::glam::{Mat4, Vec3};
use glengine::render::{Material, MeshData, Surface};
use glengine::Context;
use std::collections::HashMap;

const FIELD: Material = Material::new(Vec3::new(0.12, 0.2, 0.06), 0.9, 0.0, Surface::Grass);
const FIELD_PALE: Material = Material::new(Vec3::new(0.2, 0.24, 0.08), 0.9, 0.0, Surface::Grass);
const FIELD_DARK: Material = Material::new(Vec3::new(0.08, 0.15, 0.05), 0.9, 0.0, Surface::Grass);
const HILL: Material = Material::new(Vec3::new(0.1, 0.17, 0.09), 0.95, 0.0, Surface::Plain);
const HILL_FAR: Material = Material::new(Vec3::new(0.32, 0.4, 0.5), 1.0, 0.0, Surface::Plain);

/// Land is drawn in squares two of the ground's own wide, and meshes this wide.
const SQUARE: f32 = 2.0 * CELL;
const MESH: f32 = 160.0;
/// How many squares of level land there are past the ground's edge.
const REACH: i32 = 20;
/// The middle of the town, which the hills are round, and how much further off they are with the ring road and Oldswinford there.
const MIDDLE: Vec3 = Vec3::new(160.0, 0.0, 88.0);
const WHOLE: (Vec3, f32) = (Vec3::new(290.0, 0.0, 390.0), 760.0);

/// `towns` is how far each of the towns there are has been moved (see `towns`).
pub fn build(ctx: &mut Context, towns: &[Vec3]) -> usize {
    let mut meshes: HashMap<(i32, i32), MeshData> = HashMap::new();
    let (across, down) = ((NODES.0 as i32 - 1) / 2, (NODES.1 as i32 - 1) / 2);
    let whole = super::town::on();
    let reach = if whole { 3 * REACH + 14 } else { REACH };
    for j in -reach..down + reach {
        for i in -reach..across + reach {
            // the part the ground is cut in, which is already there
            if (0..across).contains(&i) && (0..down).contains(&j) {
                continue;
            }
            let (x, z) = (FIRST.0 + i as f32 * SQUARE, FIRST.1 + j as f32 * SQUARE);
            let in_town = |town: &Vec3| (0.0..across as f32 * SQUARE).contains(&(x - FIRST.0 - town.x)) && (0.0..down as f32 * SQUARE).contains(&(z - FIRST.1 - town.z));
            if towns.iter().any(in_town) || whole && super::town::covers(x + 0.5 * SQUARE, z + 0.5 * SQUARE) {
                continue;
            }
            let material = match ((i / 4) * 7 + (j / 3) * 13).rem_euclid(5) {
                0 => FIELD_DARK,
                1 | 2 => FIELD,
                _ => FIELD_PALE,
            };
            let corner = |x: f32, z: f32| Vec3::new(x, height(x, z), z);
            let mesh = meshes.entry(((x / MESH).floor() as i32, (z / MESH).floor() as i32)).or_default();
            mesh.add_polygon(&[corner(x, z), corner(x, z + SQUARE), corner(x + SQUARE, z + SQUARE), corner(x + SQUARE, z)], Vec3::Y, material);
        }
    }
    // the hills: a ring of them, higher at some points, with a paler ring behind
    let mut hills = MeshData::default();
    let middle = MIDDLE + towns.iter().sum::<Vec3>() / towns.len() as f32;
    let past = towns.iter().map(|town| (MIDDLE + town).distance(middle)).fold(0.0, f32::max);
    let (middle, past) = if whole { WHOLE } else { (middle, past) };
    for (inner, outer, rise, material) in [(345.0, 480.0, 24.0, HILL), (470.0, 640.0, 40.0, HILL_FAR)] {
        for k in 0..48 {
            let (a0, a1) = (k as f32 * std::f32::consts::TAU / 48.0, (k + 1) as f32 * std::f32::consts::TAU / 48.0);
            let (h0, h1) = (rise * (0.6 + 0.4 * (k as f32 * 1.7).sin()), rise * (0.6 + 0.4 * ((k + 1) as f32 * 1.7).sin()));
            let at = |r: f32, a: f32, y: f32| middle + Vec3::new((past + r) * a.cos(), y, (past + r) * a.sin());
            hills.add_polygon(&[at(inner, a0, h0 - 4.0), at(outer, a0, -1.5), at(outer, a1, -1.5), at(inner, a1, h1 - 4.0)], Vec3::Y, material);
        }
    }
    let count = meshes.len() + 1;
    for mesh in meshes.values().chain(std::iter::once(&hills)) {
        ctx.spawn_mesh(mesh, Mat4::IDENTITY);
    }
    count
}
