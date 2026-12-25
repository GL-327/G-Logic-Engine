//! Things with a lid or a door that somebody could be put in: a chest freezer by the ends of the short aisles, a cleaners' cupboard past the
//! tills, and in the store room a wheelie bin and a covered cage. Each is thin walls round a real hollow. What they look like and where
//! they stand are guesses.

use super::inside::panel;
use super::plan::*;
use super::shelving::slab;
use super::stuff::{self, Stuff};
use glengine::glam::{Quat, Vec3};
use glengine::physics::{Body, Shape};
use glengine::render::{Material, MeshData, Surface};
use glengine::{Context, Destructible, Kit, ObjectId};
use std::sync::Arc;

pub struct Hide {
    pub name: &'static str,
    /// Its lid or door: a kinematic body, built shut.
    pub lid: ObjectId,
    /// A point on the hinge and the way it runs, in the world.
    pub hinge: (Vec3, Vec3),
    /// How far round that it goes to stand open, radians.
    pub opens: f32,
    /// The middle of the room inside and half its size, in its own axes, which `turn` turns to the world's.
    pub inside: (Vec3, Vec3),
    pub turn: Quat,
}

const fn plain(r: f32, g: f32, b: f32, rough: f32) -> Material {
    Material::new(Vec3::new(r, g, b), rough, 0.0, Surface::Plain)
}
const WHITE: Material = plain(0.8, 0.81, 0.81, 0.35);
const CREAM: Material = plain(0.74, 0.69, 0.54, 0.5);
const GREY: Material = plain(0.1, 0.105, 0.11, 0.55);
const BLACK: Material = plain(0.02, 0.021, 0.024, 0.6);
const BLUE: Material = plain(0.01, 0.05, 0.2, 0.5);
const COVER: Material = plain(0.05, 0.09, 0.2, 0.75);
const STEEL: Material = Material::new(Vec3::new(0.42, 0.43, 0.45), 0.35, 0.9, Surface::Metal);
/// Thick moulded plastic, as bins are.
const MOULDED: Stuff = Stuff { breaks: Destructible { toughness: 70.0, ..stuff::PLASTIC.breaks }, density: 950.0, ..stuff::PLASTIC };

type Part = ([f32; 3], [f32; 3]);

/// Something hollow in its own space, its foot on the floor and its front towards z: its walls, its lid and what the lid turns on.
struct Hollow {
    name: &'static str,
    key: u64,
    walls: Vec<(Part, Material)>,
    /// What's only drawn: wheels, bars and handles.
    trim: MeshData,
    made: Stuff,
    lid: Part,
    lid_looks: (Material, MeshData),
    hinge: (Vec3, Vec3),
    opens: f32,
    room: Part,
}

fn stand(ctx: &mut Context, thing: Hollow, at: Vec3, turn: Quat) -> Hide {
    let mut kit = Kit::default();
    kit.mesh.append(&thing.trim);
    let mut solids = Vec::new();
    for ((low, high), looks) in thing.walls {
        let (low, high) = (Vec3::from(low), Vec3::from(high));
        panel(&mut kit, low, high, looks, thing.made);
        solids.push([low, high]);
    }
    ctx.spawn_kit(thing.key, &Arc::new(kit), at, turn, &solids);
    // the lid's drawn about its own middle
    let (low, high) = (Vec3::from(thing.lid.0), Vec3::from(thing.lid.1));
    let (middle, half) = ((low + high) * 0.5, (high - low) * 0.5);
    let (looks, handle) = thing.lid_looks;
    let mut mesh = MeshData::default();
    slab(&mut mesh, low, high, looks);
    mesh.append(&handle);
    for v in &mut mesh.vertices {
        v.position = (Vec3::from(v.position) - middle).to_array();
        v.rest = v.position;
    }
    let body = Body::new_kinematic(Shape::cuboid(half)).with_position(at + turn * middle).with_rotation(turn);
    let lid = ctx.spawn_with_mesh(body, mesh, looks);
    let (low, high) = (Vec3::from(thing.room.0), Vec3::from(thing.room.1));
    Hide { name: thing.name, lid, hinge: (at + turn * thing.hinge.0, turn * thing.hinge.1), opens: thing.opens, inside: (at + turn * ((low + high) * 0.5), (high - low) * 0.5), turn }
}

/// Five sides of a box from `low` to `high`, `thick` through, open at the top or, if `front`, towards z.
fn sides(low: [f32; 3], high: [f32; 3], thick: f32, front: bool, looks: Material) -> Vec<(Part, Material)> {
    let ([x0, y0, z0], [x1, y1, z1]) = (low, high);
    let last = if front { ([x0, y1 - thick, z0], [x1, y1, z1]) } else { ([x0, y0, z1 - thick], [x1, y1, z1]) };
    let (up, out) = if front { (y1 - thick, z1) } else { (y1, z1 - thick) };
    [([x0, y0, z0], [x1, y0 + thick, out]), ([x0, y0 + thick, z0], [x1, up, z0 + thick]), ([x0, y0 + thick, z0 + thick], [x0 + thick, up, out]), ([x1 - thick, y0 + thick, z0 + thick], [x1, up, out]), last].map(|part| (part, looks)).to_vec()
}

fn freezer() -> Hollow {
    let mut trim = MeshData::default();
    slab(&mut trim, Vec3::new(-0.82, 0.0, -0.35), Vec3::new(0.82, 0.14, 0.34), BLACK);
    slab(&mut trim, Vec3::new(-0.86, 0.52, 0.38), Vec3::new(0.86, 0.66, 0.384), BLUE);
    let mut handle = MeshData::default();
    slab(&mut handle, Vec3::new(-0.16, 0.86, 0.38), Vec3::new(0.16, 0.89, 0.41), STEEL);
    Hollow {
        name: "chest freezer",
        key: 0x71D0,
        walls: sides([-0.86, 0.14, -0.38], [0.86, 0.84, 0.38], 0.06, false, WHITE),
        trim,
        made: stuff::SHEET,
        lid: ([-0.86, 0.843, -0.38], [0.86, 0.9, 0.38]),
        lid_looks: (WHITE, handle),
        hinge: (Vec3::new(0.0, 0.843, -0.38), Vec3::X),
        opens: -1.4,
        room: ([-0.8, 0.2, -0.32], [0.8, 0.84, 0.32]),
    }
}

fn bin() -> Hollow {
    let mut trim = MeshData::default();
    for (x, z) in [(-0.56, -0.42), (0.56, -0.42), (-0.56, 0.42), (0.56, 0.42)] {
        trim.append(&glengine::tube(Vec3::new(x - 0.025, 0.1, z), Vec3::new(x + 0.025, 0.1, z), 0.1, 0.1, 12, BLACK));
        slab(&mut trim, Vec3::new(x - 0.05, 0.16, z - 0.05), Vec3::new(x + 0.05, 0.22, z + 0.05), STEEL);
    }
    for z in [-0.54, 0.54] {
        slab(&mut trim, Vec3::new(-0.7, 1.12, z - 0.02), Vec3::new(0.7, 1.22, z + 0.02), GREY);
    }
    let mut handle = MeshData::default();
    slab(&mut handle, Vec3::new(-0.3, 1.3, 0.53), Vec3::new(0.3, 1.33, 0.58), BLUE);
    slab(&mut handle, Vec3::new(-0.6, 1.33, -0.44), Vec3::new(0.6, 1.36, 0.44), BLUE);
    Hollow {
        name: "wheelie bin",
        key: 0x71D1,
        walls: sides([-0.68, 0.2, -0.53], [0.68, 1.27, 0.53], 0.05, false, GREY),
        trim,
        made: MOULDED,
        lid: ([-0.69, 1.273, -0.54], [0.69, 1.33, 0.54]),
        lid_looks: (BLUE, handle),
        hinge: (Vec3::new(0.0, 1.273, -0.54), Vec3::X),
        opens: -1.45,
        room: ([-0.63, 0.25, -0.48], [0.63, 1.27, 0.48]),
    }
}

fn cupboard() -> Hollow {
    let mut handle = MeshData::default();
    slab(&mut handle, Vec3::new(0.46, 0.98, 0.5), Vec3::new(0.49, 1.14, 0.54), STEEL);
    slab(&mut handle, Vec3::new(-0.56, 0.06, 0.5), Vec3::new(0.56, 0.3, 0.504), STEEL);
    Hollow {
        name: "cleaners' cupboard",
        key: 0x71D2,
        walls: sides([-0.62, 0.0, -0.5], [0.62, 2.2, 0.45], 0.06, true, CREAM),
        trim: MeshData::default(),
        made: stuff::BOARD,
        lid: ([-0.62, 0.01, 0.453], [0.62, 2.2, 0.5]),
        lid_looks: (CREAM, handle),
        hinge: (Vec3::new(-0.62, 0.0, 0.5), Vec3::Y),
        opens: -1.75,
        room: ([-0.56, 0.06, -0.44], [0.56, 2.14, 0.45]),
    }
}

fn cage() -> Hollow {
    let mut trim = MeshData::default();
    for (x, z) in [(-0.34, -0.36), (0.34, -0.36), (-0.34, 0.36), (0.34, 0.36)] {
        trim.append(&glengine::tube(Vec3::new(x - 0.02, 0.06, z), Vec3::new(x + 0.02, 0.06, z), 0.06, 0.06, 10, BLACK));
    }
    for x in [-0.425, 0.425] {
        for k in 0..5 {
            let z = -0.42 + 0.2 * k as f32;
            trim.append(&glengine::tube(Vec3::new(x, 0.12, z), Vec3::new(x, 1.76, z), 0.011, 0.011, 5, STEEL));
        }
        trim.append(&glengine::tube(Vec3::new(x, 0.95, -0.42), Vec3::new(x, 0.95, 0.4), 0.011, 0.011, 5, STEEL));
    }
    let mut handle = MeshData::default();
    for y in [0.4, 0.95, 1.5] {
        slab(&mut handle, Vec3::new(-0.41, y, 0.43), Vec3::new(0.41, y + 0.04, 0.434), BLACK);
    }
    Hollow {
        name: "roll cage",
        key: 0x71D3,
        walls: sides([-0.41, 0.12, -0.43], [0.41, 1.76, 0.4], 0.025, true, COVER),
        trim,
        made: Stuff { density: 400.0, ..stuff::SHEET },
        lid: ([-0.41, 0.125, 0.403], [0.41, 1.76, 0.43]),
        lid_looks: (COVER, handle),
        hinge: (Vec3::new(-0.41, 0.0, 0.43), Vec3::Y),
        opens: -1.9,
        room: ([-0.385, 0.145, -0.405], [0.385, 1.735, 0.4]),
    }
}

pub fn build(ctx: &mut Context) -> Vec<Hide> {
    [freezer(), bin(), cupboard(), cage()].into_iter().zip(HIDES).map(|(thing, (at, facing))| stand(ctx, thing, at, Quat::from_rotation_y(facing.x.atan2(facing.z)))).collect()
}
