//! What the shop's made of: how each thing in it breaks, what it weighs and what a bullet meets in it.
//!
//! What blow (N·s) each takes is an estimate, set between what it has to stand and what it doesn't: somebody running into something
//! brings 70 or 80 with each part of them, a kick 50, a sledgehammer about 50, a cannonball 140 and a car at a walk a couple of
//! thousand. Whatever it is gives way to a few of the same in one place.

use super::outside::looks::CONCRETE;
use glengine::glam::Vec3;
use glengine::render::{Material, Surface};
use glengine::{Destructible, Failure, Gives, Grain, Substance};

#[derive(Clone, Copy)]
pub struct Stuff {
    pub breaks: Destructible,
    pub gives: Gives,
    pub substance: Substance,
    /// kg/m³, of all the room it takes up.
    pub density: f32,
}

const fn lumps(inner: Material, toughness: f32, pieces: usize, strength: f32, grain: Grain) -> Destructible {
    Destructible { inner, toughness, failure: Failure::Crumble { pieces }, min_volume: 0.0002, strength, grain }
}

const fn rough(r: f32, g: f32, b: f32) -> Material {
    Material::new(Vec3::new(r, g, b), 1.0, 0.0, Surface::Broken)
}

const fn sheet(toughness: f32, stiffness: f32, max_depth: f32) -> Destructible {
    Destructible { inner: Material::STEEL, toughness, failure: Failure::Dent { stiffness, max_depth }, min_volume: 0.0, strength: 0.0, grain: Grain::None }
}

const fn stuff(breaks: Destructible, substance: Substance, density: f32) -> Stuff {
    Stuff { breaks, gives: Gives::Through, substance, density }
}

pub const SLAB: Stuff = stuff(lumps(rough(0.52, 0.5, 0.47), 400.0, 18, 3.0e6, Grain::None), Substance::Concrete, 2300.0);
/// Walls of block with panels or render on them.
pub const BLOCKWORK: Stuff = stuff(lumps(rough(0.55, 0.54, 0.52), 180.0, 18, 3.0e6, Grain::None), Substance::Concrete, 2000.0);
pub const BRICK: Stuff = stuff(lumps(Material::new(Vec3::new(0.3, 0.1, 0.06), 0.95, 0.0, Surface::Stone), 220.0, 11, 2.5e6, Grain::Across), Substance::Brick, 1900.0);
/// Stud walls and boxed-in columns: board on a frame, mostly air.
pub const BOARD: Stuff = stuff(lumps(rough(0.8, 0.79, 0.76), 60.0, 14, 1.0e6, Grain::None), Substance::Plaster, 300.0);
/// A suspended ceiling of mineral fibre tiles.
pub const TILES: Stuff = stuff(lumps(rough(0.74, 0.73, 0.69), 5.0, 16, 4.0e5, Grain::None), Substance::Plaster, 300.0);
/// Veneered chipboard, as counters and tills are faced with.
pub const CHIPBOARD: Stuff = stuff(lumps(Material::new(Vec3::new(0.46, 0.35, 0.22), 0.95, 0.0, Surface::Wood), 48.0, 12, 8.0e6, Grain::Long), Substance::Wood, 680.0);
pub const TIMBER: Stuff = stuff(lumps(Material::new(Vec3::new(0.4, 0.27, 0.15), 0.95, 0.0, Surface::Wood), 130.0, 12, 4.0e6, Grain::Long), Substance::Wood, 550.0);
/// Steel a millimetre or so thick, folded into boxes and shelves. The weight's of the box.
pub const SHEET: Stuff = stuff(sheet(28.0, 900.0, 0.25), Substance::Steel, 900.0);
/// Slats of a roller shutter.
pub const SHUTTER: Stuff = stuff(sheet(28.0, 700.0, 0.6), Substance::Steel, 250.0);
/// A steel box section holding a building up: it's knocked in a few centimetres at the most.
pub const COLUMN: Stuff = stuff(sheet(1200.0, 90_000.0, 0.07), Substance::Steel, 1700.0);
/// A window in its frame: the glass goes first, and the wood with it.
pub const SASH: Stuff = stuff(lumps(Material::new(Vec3::new(0.3, 0.33, 0.32), 0.3, 0.0, Surface::Broken), 6.0, 12, 8.0e6, Grain::None), Substance::Glass, 900.0);
/// Cornices, sills and copings: stone and plaster that comes away from the wall it's on.
pub const MOULDING: Stuff = stuff(lumps(rough(0.62, 0.6, 0.55), 90.0, 10, 2.0e6, Grain::Across), Substance::Stone, 2000.0);
/// A floor of boards on joists, or a flat roof of them under felt.
pub const JOISTS: Stuff = stuff(lumps(Material::new(Vec3::new(0.4, 0.27, 0.15), 0.95, 0.0, Surface::Wood), 150.0, 12, 4.0e6, Grain::Long), Substance::Wood, 250.0);
/// Slates or tiles on battens and rafters.
pub const TILED: Stuff = stuff(lumps(rough(0.2, 0.18, 0.17), 110.0, 14, 2.0e6, Grain::None), Substance::Stone, 350.0);
/// Screens, card readers and scanners.
pub const PLASTIC: Stuff = stuff(lumps(rough(0.06, 0.06, 0.07), 9.0, 8, 1.0e7, Grain::None), Substance::Plastic, 900.0);
/// Signs: printed foam board and acrylic.
pub const SIGN: Stuff = stuff(lumps(rough(0.85, 0.85, 0.84), 5.0, 9, 5.0e6, Grain::None), Substance::Plastic, 350.0);
/// A roof of insulated sheet.
pub const ROOF: Stuff = stuff(lumps(rough(0.6, 0.55, 0.36), 150.0, 14, 2.0e6, Grain::None), Substance::Aluminium, 130.0);
/// A moving walk: steel pallets on a truss.
pub const TRUSS: Stuff = stuff(lumps(Material::new(Vec3::splat(0.2), 0.6, 0.8, Surface::Metal), 900.0, 12, 2.0e8, Grain::None), Substance::Steel, 1500.0);
pub const CLOTH: Stuff = Stuff { gives: Gives::Whole, ..stuff(lumps(rough(0.5, 0.5, 0.5), 3.0, 3, 0.0, Grain::None), Substance::Soft, 60.0) };
/// Lamp posts, bollards and railings: what hits them hard enough has them out of the ground.
pub const POST: Stuff = Stuff { gives: Gives::Whole, ..stuff(sheet(420.0, 40_000.0, 0.15), Substance::Steel, 2200.0) };
/// A tub of earth with something growing in it.
pub const PLANTER: Stuff = stuff(sheet(500.0, 30_000.0, 0.3), Substance::Earth, 1500.0);
/// Chrome tube: bent out of its fixings, it comes away.
pub const RAILING: Stuff = Stuff { gives: Gives::Whole, ..stuff(sheet(70.0, 12_000.0, 0.15), Substance::Steel, 1500.0) };
/// Light lattice under a roof, by the box round its lower half.
pub const TRUSSWORK: Stuff = Stuff { gives: Gives::Whole, ..stuff(sheet(700.0, 50_000.0, 0.2), Substance::Soft, 130.0) };
/// The thin plastic blades that stand out from shelves: they snap off.
pub const BLADE: Stuff = Stuff { gives: Gives::Whole, ..stuff(lumps(rough(0.85, 0.85, 0.84), 2.5, 4, 1.0e6, Grain::None), Substance::Plastic, 300.0) };
/// The sculpture's books of thin steel, each on its wire.
pub const BOOK: Stuff = Stuff { gives: Gives::Whole, ..stuff(sheet(5.0, 3000.0, 0.05), Substance::Steel, 180.0) };
/// Strip lamps in thin steel trays.
pub const LAMP: Stuff = Stuff { gives: Gives::Whole, ..stuff(lumps(rough(0.8, 0.8, 0.8), 4.0, 5, 1.0e6, Grain::None), Substance::Plastic, 500.0) };
/// The steel tree on Bath Road: quarter-inch plate on brackets.
pub const PLATE: Stuff = Stuff { gives: Gives::Whole, ..stuff(sheet(260.0, 40_000.0, 0.1), Substance::Steel, 1200.0) };
pub const WIRE: Stuff = Stuff { gives: Gives::Whole, ..stuff(sheet(4.0, 1000.0, 0.1), Substance::Steel, 4000.0) };
pub const STOOL: Stuff = Stuff { gives: Gives::Whole, ..stuff(lumps(rough(0.05, 0.05, 0.05), 25.0, 4, 0.0, Grain::None), Substance::Plastic, 160.0) };
pub const TREE: Stuff = Stuff { gives: Gives::Whole, ..stuff(lumps(Material::new(Vec3::new(0.5, 0.38, 0.22), 0.95, 0.0, Surface::Wood), 1100.0, 10, 8.0e6, Grain::Long), Substance::Wood, 900.0) };
/// A parked car: only what it weighs holds it. By the box round it.
pub const PARKED: Stuff = Stuff { gives: Gives::Whole, ..stuff(sheet(700.0, 30_000.0, 0.35), Substance::Steel, 130.0) };
pub const TROLLEY: Stuff = Stuff { gives: Gives::Whole, ..stuff(sheet(40.0, 6000.0, 0.15), Substance::Steel, 185.0) };
pub const TARMAC: Stuff = Stuff { gives: Gives::Dug, ..stuff(lumps(rough(0.13, 0.1, 0.075), 420.0, 16, 1.0e6, Grain::None), Substance::Earth, 1900.0) };
pub const EARTH: Stuff = Stuff { gives: Gives::Dug, ..stuff(lumps(rough(0.12, 0.075, 0.04), 260.0, 16, 3.0e5, Grain::None), Substance::Earth, 1600.0) };

/// What something outside that's faced with this is made of.
pub fn behind(face: Material) -> Stuff {
    let inner = Material { color: face.color * 1.1, ..CONCRETE.broken() };
    match face.surface {
        Surface::Wood => TIMBER,
        // the slats of a shutter are told from panels by this (see `Surface::Cladding`)
        Surface::Cladding if face.metallic > 0.9 => SHUTTER,
        Surface::Brickwork | Surface::Brick => BRICK,
        Surface::Stone | Surface::Asphalt => Stuff { breaks: Destructible { inner: face.broken(), ..SLAB.breaks }, ..SLAB },
        Surface::Metal => SHEET,
        Surface::Ashlar => Stuff { breaks: Destructible { inner, ..BRICK.breaks }, ..BRICK },
        _ => BLOCKWORK,
    }
}
