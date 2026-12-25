//! The buildings anybody here would know, each put up from what it looks like and how big it's been measured to be: the old Market
//! Hall and the clock in front of it, the Old Bank, Nickolls & Perks, the Mitre, the Town Hall, the Ryemarket and
//! the Chequers. HIGH-STREET.md has where the measurements come from.

use super::fascias::Hand;
use super::ground::surface;
use super::outlines_data::Outline;
use super::scene::Frame;
use super::shopfronts::{Shop, Style, SHOP};
use super::terrace::{self, front, Dress, Face, House, Roof, Row, Tiles, What, BLANK};
use super::trades::Trade;
use super::windows::{arc, glazing, spandrels, Bay, Glazing, Head, Plan, Window};
use super::works::Facing::{self, Brick, Render, Smooth, Stone};
use super::works::{askew, paint, Sketch, Works};
use crate::shop::goods::ink;
use crate::shop::stuff;
use glengine::glam::Vec3;
use glengine::render::{Material, Surface};
use std::f32::consts::{FRAC_PI_2, TAU};

const WHITE: u32 = 0xe9e7df;
const NAVY: u32 = 0x17254a;
const OAK: u32 = 0x1c1b1c;
const GOLD: Material = Material::new(Vec3::new(0.55, 0.36, 0.08), 0.35, 0.8, Surface::Plain);

const fn window(wide: f32, tall: f32, glazing: Glazing, joinery: u32, head: Head, sill: u32) -> Window {
    Window { size: (wide, tall), glazing, joinery, head, sill: Some(sill) }
}

const fn row(up: f32, at: &'static [f32], window: Window) -> Row<'static> {
    Row { up, at, what: What::Window(window) }
}

const fn bays(up: f32, at: &'static [f32], bay: Bay) -> Row<'static> {
    Row { up, at, what: What::Bay(bay) }
}

const fn door(at: &'static [f32], wide: f32, tall: f32, color: u32, head: Head) -> Row<'static> {
    Row { up: 0.0, at, what: What::Door { size: (wide, tall), color, head } }
}

const SLATE: Tiles = Tiles::Slate(0x565b66);

/// The old Market Hall's: sashes four panes by four in cream stucco, and smaller ones over them; the same in its brick sides.
const HALL_SASH: Window = window(1.35, 2.1, Glazing::Sash(4, 2), WHITE, Head::Hood(0xd9cfb8), 0xcfc4ab);
const HALL_SMALL: Window = window(1.35, 1.4, Glazing::Sash(4, 2), WHITE, Head::Plain, 0xcfc4ab);
const HALL_SIDE: Window = window(1.1, 1.9, Glazing::Sash(4, 2), WHITE, Head::Splayed(0xd9cfb8), 0xcfc4ab);
const HALL_SIDE_SMALL: Window = window(1.1, 1.35, Glazing::Sash(4, 2), WHITE, Head::Splayed(0xd9cfb8), 0xcfc4ab);
const HALL_CORNICE: Dress<'static> = Dress::Cornice { up: 10.3, tall: 0.4, proud: 0.5, stone: 0xd9cfb8, teeth: 0.0 };
const HALL_SHOP: Shop = Shop { hand: Hand::Serif, sign: NAVY, ink: 0xd8b45a, frames: NAVY, style: Style::Timber, riser: (0.6, Smooth(NAVY)), head: [2.85, 3.6], ..SHOP };

const BANK: Facing = Stone(0xa89878);
const BANK_ROUND: Window = window(1.65, 3.9, Glazing::Lights(2, 0.0), 0x1c1d20, Head::Round(0xb8a888), 0xb0a084);
const BANK_UPPER: Window = window(1.2, 2.35, Glazing::Sash(1, 1), WHITE, Head::Hood(0xb8a888), 0xb0a084);
const BANK_EAVES: Dress<'static> = Dress::Cornice { up: 10.5, tall: 0.7, proud: 0.6, stone: 0xb0a084, teeth: 0.45 };
const BANK_FOOT: &[Dress<'static>] = &[Dress::Band { up: 0.0, tall: 0.95, proud: 0.09, stone: 0x8d8068 }, Dress::Cornice { up: 5.75, tall: 0.6, proud: 0.32, stone: 0xb0a084, teeth: 0.0 }];

const PERKS: Facing = Render(0xeceae6);
const PERKS_SASH: Window = window(0.95, 1.4, Glazing::Sash(3, 2), WHITE, Head::Plain, 0xcfccc2);

const MITRE: Facing = Brick(0x8a6a52);
const MITRE_TILES: Tiles = Tiles::Clay(0x6d675a);
const MITRE_LOW: Window = window(1.5, 1.5, Glazing::Small(3, 3, 5), 0x2b2723, Head::Moulded(0xc39a5a), 0xc39a5a);
const MITRE_UP: Window = window(1.2, 1.3, Glazing::Small(2, 2, 3), 0xe8e0cc, Head::Plain, OAK);

const TERRACOTTA: u32 = 0xa65440;
const TOWN: Facing = Brick(0x9c4a36);
const TOWN_ROUND: Window = window(1.05, 2.2, Glazing::Lights(2, 0.0), 0x3a3230, Head::Round(TERRACOTTA), TERRACOTTA);
const TOWN_GROUND: Window = window(1.5, 2.5, Glazing::Lights(2, 0.25), 0xe4e2da, Head::Round(TERRACOTTA), TERRACOTTA);
const TOWN_WIDE: Window = window(2.1, 2.2, Glazing::Lights(3, 0.3), 0xe4e2da, Head::Bricks(0xb0603f), TERRACOTTA);
const TOWN_BANDS: &[Dress<'static>] = &[Dress::Cornice { up: 4.4, tall: 0.4, proud: 0.22, stone: TERRACOTTA, teeth: 0.0 }, Dress::Cornice { up: 8.75, tall: 0.45, proud: 0.35, stone: TERRACOTTA, teeth: 0.0 }];

/// The Ryemarket's windows, boxed out over dark panels, and the fronts under its canopy.
const BOXED: Bay = Bay { plan: Plan::Square, wide: 1.9, deep: 0.4, tall: 3.1, storeys: &[(0.8, 2.3)], glazing: Glazing::Lights(2, 0.0), joinery: 0xf0f0ec, panels: Smooth(0x34363a), roof: (0x34363a, 0.05) };
const COFFEE: Shop = Shop { sign: 0x2f3b35, frames: 0x2f3b35, riser: (0.4, Smooth(0x2f3b35)), head: [2.75, 3.5], ..SHOP };
const SUGAR: Shop = Shop { sign: 0x13231f, ink: 0xef8fb4, frames: 0x13231f, hand: Hand::Script, riser: (0.5, Smooth(0x13231f)), head: [2.75, 3.5], ..SHOP };


#[rustfmt::skip]
pub const LANDMARKS: &[House] = &[
    // the old Market Hall: down Market Street, facing the clock, and facing the square
    House { id: 150398106, floors: &[3.9, 7.2, 10.7], back: Brick(0x8f4a36), roof: Roof::Lead(0.3), stacks: &[(3.0, 8.0, 3.0)], faces: &[
        Face { side: 0, wall: Brick(0xa5553a), rows: &[row(4.4, &[2.6, 6.4, 10.2, 14.0], HALL_SIDE), row(7.65, &[2.6, 6.4, 10.2, 14.0], HALL_SIDE_SMALL)], dress: &[Dress::Cornice { up: 10.3, tall: 0.4, proud: 0.35, stone: 0xd9cfb8, teeth: 0.0 }],
            shops: &[
                Shop { wide: 6.0, sign: 0x24312c, frames: 0x24312c, ..HALL_SHOP },
                Shop { name: "Rimskis", under: "CAFE", wide: 6.0, door: 0.8, trade: Trade::Cafe, ..HALL_SHOP },
                Shop { wide: 5.0, way: 0.0, back: 0.0, trade: Trade::Through, ..HALL_SHOP },
            ], ..BLANK },
        Face { side: 1, span: [0.0, 4.6], wall: Render(0xd6ccb3), rows: &[row(4.4, &[2.45], HALL_SASH), row(7.6, &[2.45], HALL_SMALL)], dress: &[HALL_CORNICE],
            shops: &[Shop { name: "RIMSKIS CAFE", way: 0.0, back: 0.0, trade: Trade::Through, ..HALL_SHOP }], ..BLANK },
        Face { side: 1, span: [4.6, 8.5], wall: Render(0xd6ccb3), rows: &[Row { up: 0.0, at: &[1.95], what: What::Way { size: (2.6, 4.6), rise: 0.12, stone: 0xb3a37f } }, row(7.6, &[1.95], HALL_SMALL)], dress: &[HALL_CORNICE], ..BLANK },
        Face { side: 1, span: [8.5, 99.0], wall: Render(0xd6ccb3), rows: &[row(4.4, &[2.15], HALL_SASH), row(7.6, &[2.15], HALL_SMALL)], dress: &[HALL_CORNICE],
            shops: &[Shop { trade: Trade::Bar, ..HALL_SHOP }], ..BLANK },
        Face { side: 2, span: [0.0, 12.0], wall: Brick(0xa5553a), rows: &[
                row(4.4, &[2.4, 6.2, 10.0], HALL_SIDE), row(7.65, &[2.4, 6.2, 10.0], HALL_SIDE_SMALL), row(1.35, &[2.4, 5.6], window(1.2, 1.3, Glazing::Sash(4, 1), WHITE, Head::Splayed(0xd9cfb8), 0xcfc4ab)),
                door(&[9.2], 1.3, 2.9, 0x1c1d20, Head::Round(0xb0603f)),
            ], dress: &[Dress::Band { up: 10.35, tall: 0.35, proud: 0.12, stone: 0xb3a37f }], ..BLANK },
        Face { side: 2, span: [12.0, 99.0], wall: Brick(0xa5553a), rows: &[row(4.4, &[2.9], HALL_SIDE), row(7.65, &[2.9], HALL_SIDE_SMALL)], dress: &[Dress::Band { up: 10.35, tall: 0.35, proud: 0.12, stone: 0xb3a37f }],
            shops: &[Shop { name: "UK Barber Shop", hand: Hand::Script, sign: 0xf0f0ee, ink: 0x1c2f6e, frames: 0x1c1d20, style: Style::Timber, riser: (0.6, Smooth(0x1c1d20)), door: 0.3, trade: Trade::Barber, ..SHOP }], ..BLANK },
    ] },
    // the Old Bank: Coventry Street, three faces of the curve at the point, and the side to the square
    House { id: 200186214, floors: &[6.2, 11.2], back: Brick(0x8a4a38), roof: Roof::Mansard { steep: 2.7, back: 1.5, tiles: SLATE, sides: 5 }, stacks: &[(5.2, 2.6, 4.9), (13.4, 2.6, 4.9)], faces: &[
        Face { side: 0, rise: [0.0, 6.0], wall: BANK, rows: &[row(1.3, &[1.9, 5.05, 8.2, 11.35, 14.5, 17.65], BANK_ROUND)], dress: BANK_FOOT, ..BLANK },
        Face { side: 0, rise: [6.0, 11.2], wall: Brick(0xb04c2f), rows: &[row(7.2, &[1.9, 5.05, 8.2, 11.35, 14.5, 17.65], BANK_UPPER)],
            dress: &[BANK_EAVES, Dress::Dormers { at: &[1.9, 5.05, 8.2, 11.35, 14.5, 17.65], up: 11.6, back: 0.45, size: (0.95, 1.2), joinery: WHITE }], ..BLANK },
        Face { side: 1, rise: [0.0, 6.0], wall: BANK, dress: BANK_FOOT, ..BLANK },
        Face { side: 1, rise: [6.0, 11.2], wall: BANK, dress: &[BANK_EAVES], ..BLANK },
        Face { side: 2, rise: [0.0, 6.0], wall: BANK, rows: &[door(&[1.0], 1.55, 3.2, 0x4a2a1a, Head::Plain)],
            dress: &[Dress::Words { text: "OLD BANK", u: 0.28, up: 4.75, tall: 0.24, hand: Hand::Serif, ink: 0x4a4234 }, Dress::Panel { u: [0.05, 1.95], v: [4.0, 4.3], proud: 0.18, facing: Smooth(0xb0a084) }, Dress::Cornice { up: 5.75, tall: 0.6, proud: 0.32, stone: 0xb0a084, teeth: 0.0 }], ..BLANK },
        Face { side: 2, rise: [6.0, 11.2], wall: BANK, rows: &[row(7.2, &[1.0], BANK_UPPER)], dress: &[BANK_EAVES], ..BLANK },
        Face { side: 3, rise: [0.0, 6.0], wall: BANK, dress: BANK_FOOT, ..BLANK },
        Face { side: 3, rise: [6.0, 11.2], wall: BANK, dress: &[BANK_EAVES], ..BLANK },
        Face { side: 4, rise: [0.0, 6.0], wall: BANK, rows: &[row(1.3, &[2.0, 5.15, 8.3], BANK_ROUND)], dress: BANK_FOOT, ..BLANK },
        Face { side: 4, rise: [6.0, 11.2], wall: Brick(0xb04c2f), rows: &[row(7.2, &[2.0, 5.15, 8.3], BANK_UPPER)],
            dress: &[BANK_EAVES, Dress::Dormers { at: &[2.0, 5.15, 8.3], up: 11.6, back: 0.45, size: (0.95, 1.2), joinery: WHITE }], ..BLANK },
    ] },
    // Nickolls & Perks with the house next to it, and round the corner into Coventry Street
    House { id: 200186227, floors: &[3.5, 6.5], back: Render(0xdedcd4), roof: Roof::Hipped { deep: 8.5, up: 2.9, tiles: Tiles::Clay(0x7a4a3c) }, stacks: &[(6.3, 4.0, 4.4)], faces: &[
        Face { side: 0, span: [0.0, 6.2], wall: PERKS,
            rows: &[bays(3.7, &[1.75, 4.5], Bay { plan: Plan::Canted, wide: 1.9, deep: 0.55, tall: 2.3, storeys: &[(0.5, 2.0)], glazing: Glazing::Sash(1, 1), joinery: 0x1c1d20, panels: Smooth(0x1c1d20), roof: (0x2b2d30, 0.3) })],
            dress: &[Dress::Raised { u: [0.0, 6.2], from: 6.5, to: 9.0 }, Dress::Panel { u: [1.3, 2.2], v: [7.0, 8.2], proud: 0.012, facing: Smooth(0x24272b) }, Dress::Panel { u: [4.05, 4.95], v: [7.0, 8.2], proud: 0.012, facing: Smooth(0x24272b) }],
            shops: &[Shop { name: "ADAM'S", under: "BARBERS", hand: Hand::Bold, sign: 0x1c1d20, style: Style::Timber, frames: 0x1c1d20, riser: (0.6, Smooth(0x1c1d20)), head: [2.6, 3.3], door: 0.3, trade: Trade::Barber, ..SHOP }], ..BLANK },
        Face { side: 0, span: [6.2, 99.0], wall: PERKS,
            rows: &[
                bays(3.65, &[3.0, 9.2], Bay { plan: Plan::Canted, wide: 3.3, deep: 0.75, tall: 2.55, storeys: &[(0.55, 2.2)], glazing: Glazing::Small(2, 2, 3), joinery: 0x1c1d20, panels: Smooth(0x1c1d20), roof: (0x2b2d30, 0.35) }),
                row(4.3, &[6.1], window(0.95, 1.6, Glazing::Sash(3, 2), 0x1c1d20, Head::Plain, 0xcfccc2)),
            ],
            dress: &[
                Dress::Dutch { u: [0.1, 5.6], up: 6.5, rise: 2.5, facing: PERKS }, Dress::Dutch { u: [5.6, 12.4], up: 6.5, rise: 3.3, facing: PERKS },
                Dress::Panel { u: [2.35, 3.35], v: [6.65, 7.85], proud: 0.03, facing: Smooth(0x24272b) }, Dress::Panel { u: [8.4, 9.6], v: [6.75, 8.15], proud: 0.03, facing: Smooth(0x24272b) },
            ],
            shops: &[Shop { name: "NICKOLLS & PERKS LTD", under: "WINE & SPIRIT MERCHANTS", hand: Hand::Serif, sign: 0x17181a, ink: 0xd2aa4a, frames: 0x17181a, style: Style::Timber, door: 0.36, way: 1.3, back: 0.9, riser: (0.55, Smooth(0x17181a)), head: [2.6, 3.3], trade: Trade::Food, hangs: true, ..SHOP }], ..BLANK },
        Face { side: 1, span: [0.0, 6.6], wall: PERKS, rows: &[row(4.1, &[4.6], PERKS_SASH), row(1.1, &[4.6], window(1.6, 1.7, Glazing::Small(2, 2, 3), WHITE, Head::Plain, 0xcfccc2))],
            dress: &[Dress::Dutch { u: [2.4, 6.4], up: 6.5, rise: 2.6, facing: PERKS }, Dress::Band { up: 0.0, tall: 0.6, proud: 0.03, stone: 0x1c1d20 }], ..BLANK },
        Face { side: 1, span: [6.6, 99.0], wall: PERKS, rows: &[row(4.1, &[1.4, 4.2], PERKS_SASH), Row { up: 0.0, at: &[3.9], what: What::Way { size: (2.2, 2.6), rise: 0.1, stone: 0x1c1d20 } }, door(&[1.1], 0.95, 2.4, 0x1c1d20, Head::Pediment(0xeceae6))],
            dress: &[Dress::Dutch { u: [3.0, 5.4], up: 6.5, rise: 1.5, facing: PERKS }], ..BLANK },
    ] },
    // the Mitre: Crown Lane, the corner to the square, Lower High Street
    House { id: 150358096, floors: &[3.2, 5.9], back: MITRE, roof: Roof::Hipped { deep: 8.0, up: 3.6, tiles: MITRE_TILES }, stacks: &[(3.0, 4.0, 5.2), (12.6, 4.0, 5.6), (21.8, 7.0, 5.6)], faces: &[
        Face { side: 0, span: [0.0, 10.0], wall: MITRE, rows: &[row(1.2, &[1.8, 4.8, 8.0], MITRE_LOW), row(3.9, &[1.8, 4.8, 8.0], window(1.4, 1.3, Glazing::Small(3, 2, 3), 0x2b2723, Head::Moulded(0xc39a5a), 0xc39a5a))], ..BLANK },
        Face { side: 0, span: [10.0, 99.0], rise: [0.0, 3.2], wall: MITRE, rows: &[row(1.0, &[1.6, 5.8, 8.8, 12.4], MITRE_LOW), door(&[3.7], 1.1, 2.4, 0x3a2414, Head::Moulded(0xc39a5a))], ..BLANK },
        Face { side: 0, span: [10.0, 99.0], rise: [3.2, 5.9], jut: 0.3, wall: Render(0xf0eee6), rows: &[row(4.15, &[1.3, 3.0, 5.6, 8.0, 10.4, 12.7], MITRE_UP)],
            dress: &[Dress::Timbers { u: [0.0, 14.0], v: [3.2, 4.15], every: 0.55, color: OAK }, Dress::Timbers { u: [0.0, 14.0], v: [5.55, 5.9], every: 4.6, color: OAK }, Dress::Framed { u: [0.0, 4.2], up: 5.9, rise: 3.2, deep: 5.0, tiles: MITRE_TILES, light: (1.1, 1.0) }], ..BLANK },
        Face { side: 1, rise: [0.0, 3.2], wall: MITRE, rows: &[door(&[1.95], 1.7, 2.75, 0x3a2414, Head::Moulded(0xc39a5a))], ..BLANK },
        Face { side: 1, rise: [3.2, 5.9], jut: 0.35, wall: Render(0xf0eee6), rows: &[row(4.2, &[1.95], window(1.5, 1.35, Glazing::Small(3, 2, 3), 0xe8e0cc, Head::Plain, OAK))],
            dress: &[
                Dress::Timbers { u: [0.0, 3.9], v: [3.2, 4.15], every: 1.3, color: OAK }, Dress::Timbers { u: [0.0, 3.9], v: [5.6, 5.95], every: 3.9, color: OAK },
                Dress::Words { text: "THE MITRE", u: 0.5, up: 3.55, tall: 0.36, hand: Hand::Serif, ink: 0x6f7768 }, Dress::Framed { u: [-0.2, 4.1], up: 5.9, rise: 3.6, deep: 5.0, tiles: MITRE_TILES, light: (0.0, 0.0) },
            ], ..BLANK },
        Face { side: 2, rise: [0.0, 3.2], wall: MITRE, rows: &[row(1.0, &[1.9, 4.6, 10.8, 13.6], MITRE_LOW), door(&[7.8], 1.2, 2.4, 0x3a2414, Head::Moulded(0xc39a5a))], ..BLANK },
        Face { side: 2, rise: [3.2, 5.9], jut: 0.3, wall: Render(0xf0eee6), rows: &[row(4.15, &[1.7, 4.2, 7.8, 11.2, 13.9], MITRE_UP)],
            dress: &[Dress::Timbers { u: [0.0, 15.7], v: [3.2, 4.15], every: 0.55, color: OAK }, Dress::Timbers { u: [0.0, 15.7], v: [5.55, 5.9], every: 5.2, color: OAK }, Dress::Framed { u: [5.6, 10.0], up: 5.9, rise: 3.3, deep: 5.0, tiles: MITRE_TILES, light: (1.1, 1.0) }], ..BLANK },
    ] },
    // the Town Hall in four: the end by Smith Fields, the way in, the hall behind that, and the end by the Market Hall
    House { id: 1503980601, floors: &[4.6, 9.2], back: TOWN, roof: Roof::Lead(0.3), stacks: &[(17.6, 3.0, 4.4)], faces: &[
        Face { side: 0, wall: TOWN, rows: &[row(1.1, &[2.5, 6.6, 10.7, 14.8], TOWN_WIDE), row(5.6, &[2.5, 6.6, 10.7, 14.8], TOWN_WIDE)], dress: TOWN_BANDS, ..BLANK },
        Face { side: 1, wall: TOWN, rows: &[door(&[1.45], 1.5, 3.2, 0x3a2320, Head::Round(TERRACOTTA)), row(6.0, &[1.45], window(0.95, 1.9, Glazing::Lights(1, 0.0), 0x6a3024, Head::Round(TERRACOTTA), TERRACOTTA))], dress: TOWN_BANDS, ..BLANK },
        Face { side: 2, wall: TOWN, rows: &[row(1.0, &[1.6, 4.0, 6.4, 8.8], TOWN_GROUND), row(5.7, &[1.3, 2.55, 4.4, 5.65, 7.7, 8.95], TOWN_ROUND)],
            dress: &[
                Dress::Cornice { up: 4.4, tall: 0.4, proud: 0.22, stone: TERRACOTTA, teeth: 0.0 }, Dress::Cornice { up: 8.75, tall: 0.45, proud: 0.35, stone: TERRACOTTA, teeth: 0.3 }, Dress::Balustrade { u: [0.0, 10.4], up: 9.25, tall: 0.85, stone: TERRACOTTA, at: &[0.3, 2.9, 7.4, 10.1], urns: true },
                Dress::Gable { u: [3.0, 7.3], up: 9.3, rise: 2.2, deep: 1.2, facing: TOWN, tiles: SLATE, light: (0.0, 0.0) }, Dress::Round { u: 5.15, up: 10.0, across: 1.0, stone: TERRACOTTA },
            ], ..BLANK },
    ] },
    House { id: 1503980602, floors: &[4.0, 4.1], back: TOWN, roof: Roof::Lead(0.2), stacks: &[], faces: &[
        Face { side: 0, wall: TOWN, rows: &[row(0.9, &[2.2, 5.1, 12.9, 15.8], window(1.7, 2.3, Glazing::Small(3, 2, 4), 0x2b2723, Head::Lintel(TERRACOTTA), TERRACOTTA)), Row { up: 0.0, at: &[9.0], what: What::Way { size: (2.6, 3.4), rise: 0.35, stone: TERRACOTTA } }],
            dress: &[
                Dress::Cornice { up: 3.75, tall: 0.35, proud: 0.25, stone: TERRACOTTA, teeth: 0.0 }, Dress::Balustrade { u: [0.0, 18.0], up: 4.15, tall: 0.8, stone: TERRACOTTA, at: &[0.3, 3.6, 7.0, 11.0, 14.4, 17.7], urns: false },
                Dress::Gable { u: [7.2, 10.8], up: 4.2, rise: 1.6, deep: 0.5, facing: TOWN, tiles: SLATE, light: (0.0, 0.0) },
            ], ..BLANK },
    ] },
    House { id: 1503980603, floors: &[4.6, 9.4], back: TOWN, roof: Roof::Lead(0.3), stacks: &[], faces: &[
        Face { side: 0, wall: TOWN, rows: &[row(1.0, &[1.9, 5.0, 8.0, 11.0], window(2.0, 2.6, Glazing::Lights(3, 0.25), 0x2b2723, Head::Round(TERRACOTTA), TERRACOTTA)), row(5.7, &[1.5, 4.1, 5.35, 7.6, 8.85, 11.4], TOWN_ROUND)],
            dress: &[
                Dress::Cornice { up: 4.4, tall: 0.4, proud: 0.22, stone: TERRACOTTA, teeth: 0.0 }, Dress::Cornice { up: 8.95, tall: 0.45, proud: 0.35, stone: TERRACOTTA, teeth: 0.3 }, Dress::Balustrade { u: [0.0, 13.0], up: 9.45, tall: 0.85, stone: TERRACOTTA, at: &[0.3, 3.4, 9.6, 12.7], urns: true },
                Dress::Gable { u: [3.5, 9.5], up: 9.5, rise: 2.6, deep: 1.2, facing: TOWN, tiles: SLATE, light: (0.0, 0.0) }, Dress::Round { u: 6.5, up: 10.4, across: 1.2, stone: TERRACOTTA },
            ], ..BLANK },
    ] },
    House { id: 1503980604, floors: &[4.6, 9.6], back: TOWN, roof: Roof::Hipped { deep: 15.5, up: 5.6, tiles: SLATE }, stacks: &[], faces: &[
        Face { side: 0, wall: TOWN, rows: &[row(5.4, &[2.4, 6.8, 11.2, 15.6], window(2.0, 2.9, Glazing::Small(3, 2, 5), 0x2b2723, Head::Round(TERRACOTTA), TERRACOTTA))], dress: &[Dress::Cornice { up: 9.1, tall: 0.45, proud: 0.3, stone: TERRACOTTA, teeth: 0.0 }], ..BLANK },
    ] },
    // the Ryemarket's two corners on the High Street
    House { id: 200186297, floors: &[4.0, 9.0], back: Brick(0x8a3f32), roof: Roof::Lead(0.5), stacks: &[], faces: &[
        Face { side: 0, wall: Brick(0x8f3d30), rows: &[bays(5.45, &[2.6, 6.8, 11.0, 15.2, 19.4, 23.6, 27.8, 32.0], BOXED)], dress: &[Dress::Canopy { up: 3.7, out: 2.5, tall: 0.5 }],
            shops: &[
                Shop { name: "COSTA", wide: 9.0, hand: Hand::Bold, sign: 0x6a1b31, frames: 0x2b2b2d, trade: Trade::Cafe, ..COFFEE },
                Shop { wide: 9.0, sign: 0x9fc0a8, frames: 0xd8dadc, ..COFFEE },
                Shop { name: "Coffee#1", wide: 9.0, door: 0.3, trade: Trade::Cafe, ..COFFEE },
                Shop { wide: 8.6, way: 0.0, back: 0.0, trade: Trade::Through, ..COFFEE },
            ], ..BLANK },
        Face { side: 1, wall: Brick(0x8f3d30), rows: &[bays(5.45, &[2.2, 6.1], BOXED)], dress: &[Dress::Canopy { up: 3.7, out: 0.9, tall: 0.5 }],
            shops: &[Shop { name: "Coffee#1", way: 1.5, hangs: true, trade: Trade::Cafe, ..COFFEE }], ..BLANK },
    ] },
    House { id: 27924758, floors: &[4.0, 9.0], back: Brick(0x7a382c), roof: Roof::Lead(0.5), stacks: &[], faces: &[
        Face { side: 0, wall: Brick(0x7f3b30), rows: &[bays(5.45, &[2.4, 6.8], BOXED)], dress: &[Dress::Canopy { up: 3.7, out: 0.9, tall: 0.5 }],
            shops: &[Shop { name: "The Sugar Loaf", under: "TEAROOM & BAKERY", way: 1.4, hangs: true, trade: Trade::Cafe, ..SUGAR }], ..BLANK },
        Face { side: 1, wall: Brick(0x7f3b30), rows: &[bays(5.45, &[2.6, 7.6, 12.6, 17.6, 22.6, 27.6], BOXED)], dress: &[Dress::Canopy { up: 3.7, out: 2.5, tall: 0.5 }],
            shops: &[
                Shop { name: "The Sugar Loaf", wide: 10.0, way: 0.0, back: 0.0, trade: Trade::Through, ..SUGAR },
                Shop { wide: 10.0, sign: 0xb4ccb8, frames: 0x9fc0a8, ..COFFEE },
                Shop { wide: 10.3, sign: 0xc8161d, frames: 0xd8dadc, trade: Trade::Variety, ..COFFEE },
            ], ..BLANK },
    ] },
    // the back of it, with Boots across the end of the square
    House { id: 27853283, floors: &[4.0, 8.4], back: Brick(0x8a3f32), roof: Roof::Lead(0.5), stacks: &[], faces: &[
        Face { side: 0, wall: Brick(0x8f3d30), rows: &[bays(5.2, &[2.6, 6.6, 10.6, 14.6, 18.6], BOXED)], dress: &[Dress::Canopy { up: 3.7, out: 2.5, tall: 0.5 }],
            shops: &[
                Shop { name: "ICELAND", wide: 7.0, hand: Hand::Bold, sign: 0xc8161d, frames: 0xd8dadc, trade: Trade::Variety, ..COFFEE },
                Shop { name: "Boots", under: "PHARMACY & BEAUTY", wide: 14.0, hand: Hand::Script, sign: 0x14306e, frames: 0x14306e, way: 2.0, trade: Trade::Variety, ..COFFEE },
            ], ..BLANK },
        Face { side: 1, wall: Brick(0x8f3d30), rows: &[bays(5.2, &[2.05], BOXED)], dress: &[Dress::Canopy { up: 3.7, out: 2.0, tall: 0.5 }], shops: &[Shop { sign: 0xb4ccb8, frames: 0x9fc0a8, ..COFFEE }], ..BLANK },
        Face { side: 2, wall: Brick(0x8f3d30), rows: &[bays(5.2, &[1.4], BOXED)], dress: &[Dress::Canopy { up: 3.7, out: 1.2, tall: 0.5 }], shops: &[Shop { wide: 6.0, ..COFFEE }], ..BLANK },
        Face { side: 3, wall: Brick(0x8f3d30), dress: &[Dress::Canopy { up: 3.7, out: 1.2, tall: 0.5 }], ..BLANK },
    ] },
    // the Chequers
    House { id: 150398083, floors: &[3.6, 6.4, 8.2], back: Render(0xd0c7aa), roof: Roof::Gables { ends: &[[0.0, 4.7], [4.9, 9.6]], up: 2.7, deep: 7.0, tiles: Tiles::Clay(0x6a4636) }, stacks: &[(0.7, 3.0, 5.0)], faces: &[
        Face { side: 0, rise: [0.0, 3.6], wall: Smooth(0xd9d0b4), rows: &[row(1.0, &[1.7, 7.7], window(2.2, 1.7, Glazing::Small(3, 2, 3), 0xe8e4d4, Head::Moulded(0x4c5a2c), 0x4c5a2c)), door(&[4.7], 1.8, 2.6, 0x2b1c12, Head::Moulded(0xe4dcc4))],
            dress: &[
                Dress::Panel { u: [0.0, 3.4], v: [0.1, 0.8], proud: 0.03, facing: Smooth(0x4c5a2c) }, Dress::Panel { u: [6.0, 9.8], v: [0.1, 0.8], proud: 0.03, facing: Smooth(0x4c5a2c) },
                Dress::Panel { u: [0.3, 3.5], v: [3.05, 3.5], proud: 0.05, facing: Smooth(0x2b3a22) }, Dress::Words { text: "THE CHEQUERS INN", u: 0.45, up: 3.17, tall: 0.18, hand: Hand::Serif, ink: 0xd6b65a },
                Dress::Panel { u: [6.1, 9.3], v: [3.05, 3.5], proud: 0.05, facing: Smooth(0x2b3a22) }, Dress::Words { text: "WETHERSPOON", u: 6.6, up: 3.17, tall: 0.2, hand: Hand::Serif, ink: 0xd6b65a },
            ], ..BLANK },
        Face { side: 0, rise: [3.6, 8.2], wall: Render(0xd9d0b4), rows: &[
                row(4.2, &[1.6], window(1.2, 1.7, Glazing::Small(2, 2, 3), WHITE, Head::Plain, 0xc4baa0)), row(4.2, &[8.0], window(1.8, 1.5, Glazing::Small(3, 2, 3), WHITE, Head::Plain, 0xc4baa0)), row(6.75, &[2.35, 7.25], window(2.2, 1.15, Glazing::Small(3, 2, 2), WHITE, Head::Plain, 0xc4baa0)),
                bays(3.85, &[4.7], Bay { plan: Plan::Canted, wide: 2.3, deep: 0.6, tall: 2.35, storeys: &[(0.45, 2.1)], glazing: Glazing::Small(2, 2, 3), joinery: 0x1c1d20, panels: Smooth(0xe6e2d4), roof: (0x2b2d30, 0.3) }),
            ], ..BLANK },
    ] },
    House { id: 150398066, floors: &[3.6, 3.8], back: Render(0xe0d8c0), roof: Roof::Hipped { deep: 14.0, up: 2.4, tiles: SLATE }, stacks: &[], faces: &[] },
];

/// What goes on some of them that no other building has.
pub fn finish(works: &mut Works, outline: &Outline) {
    match outline.id {
        150398106 => market_hall(works, outline),
        200186214 => old_bank(works, outline),
        1503980602 => town_hall_tower(works, outline),
        200186297 | 27924758 => sawteeth(works, outline),
        150398066 => chequers_wing(works, outline),
        _ => {}
    }
}

/// The columns across its front and the balustrade over them.
fn market_hall(works: &mut Works, outline: &Outline) {
    let (frame, long) = front(outline, 1);
    let stone = Material::new(ink(0x8d7565) * 0.85, 0.85, 0.0, Surface::Stone);
    let (sand, cream) = (Smooth(0xb3a37f).material(), Smooth(0xd9cfb8).material());
    let at = [0.4, 4.6, 8.5, long - 0.4];
    for u in at {
        let mut s = Sketch::new(frame);
        for k in 0..9 {
            let v = -0.6 + 0.5 * k as f32;
            s.boxed([u - 0.42, u + 0.42], [v + 0.015, v + 0.49], [0.0, 0.3], sand);
        }
        works.thing(frame, [u - 0.42, u + 0.42], [-0.6, 3.9], [0.0, 0.3], s, stuff::MOULDING);
        let mut s = Sketch::new(frame);
        s.boxed([u - 0.4, u + 0.4], [3.9, 4.15], [0.0, 0.34], cream);
        s.post((u, 0.02), [4.15, 9.5], [0.33, 0.29], 16, stone);
        // the ribs between the flutes, which is all that's seen of them from over the road
        for k in 0..7 {
            let a = FRAC_PI_2 + (k as f32 - 3.0) * 0.42;
            s.post((u + 0.325 * a.cos(), 0.02 + 0.325 * a.sin()), [4.3, 9.4], [0.025, 0.022], 4, Material { color: stone.color * 0.8, ..stone });
        }
        s.post((u, 0.02), [9.5, 9.8], [0.3, 0.42], 12, cream);
        s.boxed([u - 0.42, u + 0.42], [9.8, 10.3], [0.0, 0.4], cream);
        works.thing(frame, [u - 0.33, u + 0.33], [3.9, 10.3], [0.0, 0.34], s, stuff::MOULDING);
    }
    // a blind half round over the way in
    let mut s = Sketch::new(frame);
    s.cut_out(&arc(6.55, 5.05, 1.3, 14), 0.0, 0.03, Render(0xcabf9f).material());
    super::windows::ring(&mut s, 6.55, 5.05, 1.3, 0.2, 0.07, cream);
    works.thing(frame, [5.4, 7.7], [5.05, 6.2], [0.0, 0.05], s, stuff::MOULDING);
    let stone = 0xd9cfb8;
    terrace::dress(
        works,
        frame,
        long,
        Render(0xd6ccb3),
        &[
            Dress::Balustrade { u: [0.0, 4.6], up: 10.75, tall: 1.05, stone, at: &at, urns: false },
            Dress::Balustrade { u: [8.5, long], up: 10.75, tall: 1.05, stone, at: &at[2..], urns: false },
            Dress::Raised { u: [4.8, 8.3], from: 10.7, to: 11.75 },
        ],
    );
}

/// A round open-sided turret with a dome on it, its foot at `v`.
#[allow(clippy::too_many_arguments)]
fn cupola(works: &mut Works, frame: Frame, (u, w): (f32, f32), v: f32, radius: f32, tall: f32, body: Material, dome: Material) {
    let mut s = Sketch::new(frame);
    let (sill, spring) = (v + 0.22 * tall, v + 0.55 * tall);
    s.post((u, w), [v, sill], [radius * 1.08, radius], 12, body);
    let piers = 8;
    for k in 0..piers {
        let a = TAU * (k as f32 + 0.5) / piers as f32;
        let thick = 0.13 * radius + 0.02;
        s.post((u + 0.86 * radius * a.cos(), w + 0.86 * radius * a.sin()), [sill, spring], [thick, thick], 5, body);
    }
    s.post((u, w), [spring, spring + 0.09 * tall], [radius, radius * 1.18], 14, body);
    s.post((u, w), [spring + 0.09 * tall, spring + 0.13 * tall], [radius * 1.18, radius * 1.18], 14, body);
    // the dome in rings, and a point on it
    let base = spring + 0.13 * tall;
    let mut from = (radius * 1.02, base);
    for k in 1..=6 {
        let a = FRAC_PI_2 * k as f32 / 6.0;
        let to = (radius * 1.02 * a.cos().max(0.06), base + 0.24 * tall * a.sin());
        s.post((u, w), [from.1, to.1], [from.0, to.0], 14, dome);
        from = to;
    }
    s.post((u, w), [from.1, from.1 + 0.05 * tall], [0.05, 0.1], 7, dome);
    s.post((u, w), [from.1 + 0.05 * tall, v + tall], [0.05, 0.012], 5, dome);
    let half = 0.8 * radius;
    works.thing(frame, [u - half, u + half], [v, base + 0.15 * tall], [w - half, w + half], s, stuff::BOARD);
}

fn old_bank(works: &mut Works, outline: &Outline) {
    let (frame, _) = front(outline, 0);
    let lead = Material::new(ink(0x8b968f) * 0.7, 0.6, 0.2, Surface::Plain);
    let [u, w] = terrace::within(frame, (106.6, -36.3));
    let mut s = Sketch::new(frame);
    s.post((u, w), [10.9, 12.6], [1.35, 1.3], 14, Smooth(0xb0a084).material());
    works.thing(frame, [u - 1.0, u + 1.0], [10.9, 12.6], [w - 1.0, w + 1.0], s, stuff::MOULDING);
    cupola(works, frame, (u, w), 12.5, 0.95, 4.6, paint(WHITE).material(), lead);
}

/// The tower between the Town Hall's south end and its way in: rusticated corners, an oval in each face, a belfry open on all four
/// sides, gables, urns, and a spire up to a copper lantern.
fn town_hall_tower(works: &mut Works, outline: &Outline) {
    let (frame, _) = front(outline, 0);
    // it stands off the south end of the low front, and out from it a little
    const WIDE: f32 = 5.1;
    let (a, b, face) = (-WIDE, 0.0, 0.35);
    let brick = TOWN.material();
    let clay = Smooth(TERRACOTTA).material();
    let corners = [(a, face), (b, face), (b, face - WIDE), (a, face - WIDE)];
    let sides: [Frame; 4] = std::array::from_fn(|k| askew(frame, corners[k], corners[(k + 1) % 4]));
    let around = |s: &mut Sketch, v: [f32; 2], by: f32, material: Material| s.all_round([a - by, b + by], v, [face - WIDE - by, face + by], material);
    let mut s = Sketch::new(frame);
    around(&mut s, [-1.0, 17.3], 0.0, brick);
    for (v, by) in [([4.4, 4.8], 0.16), ([9.0, 9.4], 0.16), ([13.2, 13.45], 0.1), ([17.0, 17.6], 0.3)] {
        around(&mut s, v, by, clay);
    }
    for side in sides {
        let mut f = Sketch::new(side);
        for k in 0..34 {
            let v = 0.5 * k as f32;
            for end in [[0.0, 0.55], [WIDE - 0.55, WIDE]] {
                f.boxed(end, [v + 0.03, v + 0.47], [0.0, 0.07], clay);
            }
        }
        for u in [1.75, 3.35] {
            glazing(&mut f, [u - 0.45, u + 0.45], [5.6, 7.6], 0.02, Glazing::Lights(1, 0.0), paint(0x3a3230));
            for (u, v, out) in [([u - 0.6, u - 0.45], [5.5, 7.7], 0.08), ([u + 0.45, u + 0.6], [5.5, 7.7], 0.08), ([u - 0.6, u + 0.6], [7.7, 7.95], 0.1)] {
                f.boxed(u, v, [0.0, out], clay);
            }
        }
        let oval = |r: f32| -> Vec<(f32, f32)> { (0..16).map(|k| TAU * k as f32 / 16.0).map(|t| (2.55 + r * t.cos(), 15.2 + r * t.sin())).collect() };
        f.cut_out(&oval(0.62), 0.0, 0.09, clay);
        f.face(&oval(0.42).iter().map(|&(u, v)| [u, v, 0.093]).collect::<Vec<_>>(), Material::new(Vec3::new(0.03, 0.06, 0.06), 0.1, 0.0, Surface::Plain));
        f.cut_out(&arc(2.55, 11.2, 1.2, 12), 0.0, 0.07, clay);
        s.append(f);
    }
    works.thing(frame, [a, b], [-1.0, 17.3], [face - WIDE, face], s, TOWN.stuff());
    // the belfry, a pier at each corner with half of what's either side of it
    for (k, side) in sides.into_iter().enumerate() {
        let mut f = Sketch::new(side);
        for end in [[0.0, 1.25], [WIDE - 1.25, WIDE]] {
            f.front(end, [17.6, 21.0], 0.0, brick);
            f.back(end, [17.6, 21.0], -0.6, brick);
        }
        f.side(1.25, [17.6, 19.4], [-0.6, 0.0], true, clay);
        f.side(WIDE - 1.25, [17.6, 19.4], [-0.6, 0.0], false, clay);
        f.front([1.25, WIDE - 1.25], [20.7, 21.0], 0.0, brick);
        f.back([1.25, WIDE - 1.25], [19.4, 21.0], -0.6, brick);
        spandrels(&mut f, [1.25, WIDE - 1.25], 20.7, -0.6, brick, clay);
        super::windows::ring(&mut f, 2.55, 19.4, 1.3, 0.2, 0.06, clay);
        f.boxed([1.25, WIDE - 1.25], [18.3, 18.42], [-0.3, -0.05], clay);
        for j in 0..9 {
            let u = 1.4 + 0.29 * j as f32;
            f.boxed([u - 0.05, u + 0.05], [17.6, 18.3], [-0.22, -0.12], clay);
        }
        works.thing(side, [0.0, 1.25], [17.3, 21.0], [-1.25, 0.0], f, TOWN.stuff());
        terrace::gable(works, side, [1.0, WIDE - 1.0], 21.6, 1.5, 2.0, TOWN, SLATE, (0.0, 0.0));
        let mut f = Sketch::new(side);
        for (v, r) in [([21.6, 22.1], [0.22, 0.2]), ([22.1, 22.5], [0.12, 0.27]), ([22.5, 22.9], [0.27, 0.05])] {
            f.post((0.25, -0.25), v, r, 9, clay);
        }
        works.thing(side, [0.05, 0.45], [21.6, 22.8], [-0.45, -0.05], f, stuff::MOULDING);
        // a quarter of the spire
        let mut f = Sketch::new(side);
        let half = 0.5 * WIDE;
        for ([low, high], [from, to]) in [([21.6, 23.4], [2.3, 1.4]), ([23.4, 25.0], [1.4, 0.75])] {
            let mut slope = Sketch::new(side);
            slope.face(&[[half - from, low, from - half], [half + from, low, from - half], [half + to, high, to - half], [half - to, high, to - half]], SLATE.material());
            terrace::tiled(&mut slope, [0.0, -(high - low) / (from - to), 0.0], Some(SLATE));
            f.append(slope);
        }
        if k == 0 {
            works.thing(side, [half - 1.4, half + 1.4], [21.6, 25.0], [-half - 1.4, -half + 1.4], f, stuff::TILED);
        } else {
            works.thing(side, [half - 1.2, half + 1.2], [21.6, 23.0], [-half + 1.4, -half + 1.6], f, stuff::TILED);
        }
    }
    let mut s = Sketch::new(frame);
    around(&mut s, [20.95, 21.25], 0.2, clay);
    around(&mut s, [21.25, 21.6], 0.45, clay);
    works.thing(frame, [a, b], [21.0, 21.6], [face - WIDE, face], s, stuff::MOULDING);
    let copper = Material::new(ink(0x5f8f7f) * 0.7, 0.7, 0.1, Surface::Plain);
    cupola(works, frame, (0.5 * (a + b), face - 0.5 * WIDE), 24.9, 0.75, 3.6, copper, copper);
    cupola(works, frame, (11.0, -14.0), 14.6, 1.0, 5.6, Material::new(ink(0xd8d4c8) * 0.7, 0.8, 0.0, Surface::Plain), copper);
}

/// White boxed dormers in a row like the teeth of a saw.
fn sawteeth(works: &mut Works, outline: &Outline) {
    let white = Render(0xecece8).material();
    for side in 0..2 {
        let (frame, long) = front(outline, side);
        let count = (long / 4.4).round() as usize;
        for k in 0..count {
            let u = long * (k as f32 + 0.5) / count as f32;
            let (a, b, up, top) = (u - 1.35, u + 1.35, 9.0, 11.4);
            let mut s = Sketch::new(frame);
            // its front leans back, and it slopes up from one side to the other
            s.face(&[[a, up, 0.25], [b, up, 0.25], [b, top, -0.35], [a, top - 0.9, -0.1]], white);
            s.face(&[[a, up, -2.4], [a, up, 0.25], [a, top - 0.9, -0.1], [a, top - 0.9, -2.4]], white);
            s.face(&[[b, up, 0.25], [b, up, -2.4], [b, top, -2.4], [b, top, -0.35]], white);
            s.face(&[[a, top - 0.9, -0.1], [b, top, -0.35], [b, top, -2.4], [a, top - 0.9, -2.4]], white);
            glazing(&mut s, [u - 0.8, u + 0.8], [up + 0.3, up + 1.35], 0.26, Glazing::Lights(2, 0.0), paint(0xf0f0ec));
            for (u, v) in [([u - 0.92, u + 0.92], [up + 1.35, up + 1.45]), ([u - 0.92, u + 0.92], [up + 0.18, up + 0.3]), ([u - 0.92, u - 0.8], [up + 0.3, up + 1.35]), ([u + 0.8, u + 0.92], [up + 0.3, up + 1.35])] {
                s.boxed(u, v, [-0.1, 0.36], white);
            }
            works.thing(frame, [a, b], [up, top - 0.5], [-2.3, 0.0], s, stuff::BOARD);
        }
    }
}

/// Tall windows and a deep white eaves all the way round the low wing that curves off to the ring road.
fn chequers_wing(works: &mut Works, outline: &Outline) {
    let cream = Render(0xe0d8c0).material();
    let sides = outline.ring.len();
    for side in (0..sides).filter(|side| outline.joined >> side & 1 == 0) {
        let (frame, long) = front(outline, side);
        let mut s = Sketch::new(frame);
        s.boxed([0.0, long], [2.9, 3.6], [0.0, 0.08], cream);
        if long > 1.5 {
            let count = (long / 1.5) as usize;
            for k in 0..count {
                let u = long * (k as f32 + 0.5) / count as f32;
                glazing(&mut s, [u - 0.55, u + 0.55], [0.5, 2.7], 0.03, Glazing::Small(1, 2, 4), paint(0x3a2a20));
            }
        }
        if (3.5..4.5).contains(&long) {
            super::fascias::centred(&mut s, "CHEQUERS INN", [0.0, long], (3.1, 0.085), 0.3, Hand::Serif, paint(0x3a2a20).material(), 0.02);
        }
        works.thing(frame, [0.0, long], [2.9, 3.6], [0.0, 0.08], s, stuff::MOULDING);
    }
}

/// A white dial with a black ring, hours round it and hands at ten to two, standing on `w`.
pub fn dial(s: &mut Sketch, (u, v): (f32, f32), r: f32, iron: Material, w: f32) {
    let disc = |r: f32| -> Vec<(f32, f32)> { (0..20).map(|k| TAU * k as f32 / 20.0).map(|a| (u + r * a.cos(), v + r * a.sin())).collect() };
    s.cut_out(&disc(r), w - 0.14, 0.14, iron);
    let white = Material::new(Vec3::splat(0.75), 0.4, 0.0, Surface::Plain);
    s.face(&disc(0.84 * r).iter().map(|&(u, v)| [u, v, w + 0.003]).collect::<Vec<_>>(), white);
    let black = Material::new(Vec3::splat(0.015), 0.5, 0.0, Surface::Plain);
    let mut mark = |angle: f32, from: f32, to: f32, half: f32, out: f32| {
        let (way, side) = ((angle.sin(), angle.cos()), (angle.cos(), -angle.sin()));
        let at = |along: f32, across: f32| [u + r * (way.0 * along + side.0 * across), v + r * (way.1 * along + side.1 * across), w + out];
        s.face(&[at(from, half), at(to, half), at(to, -half), at(from, -half)], black);
    };
    for hour in 0..12 {
        mark(TAU * hour as f32 / 12.0, 0.62, 0.78, if hour % 3 == 0 { 0.045 } else { 0.028 }, 0.006);
    }
    mark(TAU * (1.0 + 50.0 / 60.0) / 12.0, -0.12, 0.44, 0.035, 0.012);
    mark(TAU * 50.0 / 60.0, -0.16, 0.7, 0.022, 0.018);
}

/// The town clock of 1857: a cast-iron pedestal, a fluted column and four dials.
pub fn clock(works: &mut Works, at: (f32, f32)) {
    // it's square to the front of the Market Hall
    let square = facing_out(at, surface(at.0, at.1));
    let iron = Material::new(ink(0x141a26) * 0.9, 0.35, 0.3, Surface::Plain);
    let mut s = Sketch::new(square);
    let rings = [
        ([-0.2, 0.18], [0.78, 0.76], 16, iron),
        ([0.18, 0.35], [0.7, 0.62], 16, iron),
        ([0.35, 2.1], [0.55, 0.5], 8, iron),
        ([2.1, 2.3], [0.52, 0.66], 16, iron),
        ([2.3, 2.42], [0.67, 0.64], 16, GOLD),
        ([2.42, 2.55], [0.6, 0.36], 16, iron),
        ([2.55, 2.62], [0.3, 0.3], 12, GOLD),
        ([2.62, 2.75], [0.27, 0.25], 12, iron),
    ];
    for (v, r, sides, material) in rings {
        s.post((0.0, 0.0), v, r, sides, material);
    }
    let round = |r: f32, turn: f32| {
        // going round so that what's between one point and the next faces out
        let a = -TAU * turn;
        (r * a.cos(), r * a.sin())
    };
    for k in 0..8 {
        // a panel on each side of the pedestal, outlined in gold
        let mut f = Sketch::new(askew(square, round(0.52, k as f32 / 8.0), round(0.52, (k + 1) as f32 / 8.0)));
        for (u, v) in [([0.05, 0.07], [0.55, 1.85]), ([0.33, 0.35], [0.55, 1.85]), ([0.05, 0.35], [0.55, 0.57]), ([0.05, 0.35], [1.83, 1.85])] {
            f.boxed(u, v, [0.0, 0.035], GOLD);
        }
        s.append(f);
    }
    works.thing(square, [-0.52, 0.52], [-0.2, 2.6], [-0.52, 0.52], s, stuff::COLUMN);
    let mut s = Sketch::new(square);
    s.post((0.0, 0.0), [2.75, 5.8], [0.185, 0.15], 14, iron);
    for k in 0..10 {
        s.post(round(0.17, k as f32 / 10.0), [2.95, 5.6], [0.018, 0.013], 4, iron);
    }
    for (v, r, material) in [([5.7, 5.8], [0.18, 0.2], GOLD), ([5.8, 6.02], [0.16, 0.27], iron), ([6.02, 6.1], [0.27, 0.27], GOLD)] {
        s.post((0.0, 0.0), v, r, 14, material);
    }
    s.all_round([-0.24, 0.24], [6.1, 6.4], [-0.24, 0.24], iron);
    s.all_round([-0.4, 0.4], [6.45, 7.68], [-0.4, 0.4], iron);
    let corners = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)];
    for k in 0..4 {
        let mut f = Sketch::new(askew(square, corners[k], corners[(k + 1) % 4]));
        f.boxed([0.88, 1.12], [6.16, 6.34], [-0.76, -0.73], GOLD);
        // a flattened octagon, with gold leaves on the slants
        let (low, high) = (6.42, 7.7);
        f.cut_out(&[(0.6, low), (1.4, low), (1.72, 6.78), (1.72, 7.34), (1.4, high), (0.6, high), (0.28, 7.34), (0.28, 6.78)], -0.7, 0.25, iron);
        dial(&mut f, (1.0, 7.06), 0.56, iron, -0.4);
        for (u, v) in [(0.44, 6.59), (1.56, 6.59), (0.44, 7.53), (1.56, 7.53)] {
            f.boxed([u - 0.09, u + 0.09], [v - 0.09, v + 0.09], [-0.5, -0.4], GOLD);
        }
        s.append(f);
    }
    s.all_round([-0.32, 0.32], [7.7, 7.78], [-0.32, 0.32], GOLD);
    for (v, r) in [([7.78, 7.9], [0.1, 0.16]), ([7.9, 8.02], [0.16, 0.03]), ([8.02, 8.2], [0.03, 0.01])] {
        s.post((0.0, 0.0), v, r, 7, GOLD);
    }
    works.thing(square, [-0.17, 0.17], [2.6, 6.4], [-0.17, 0.17], s, stuff::COLUMN);
    works.thing(square, [-0.5, 0.5], [6.4, 7.7], [-0.5, 0.5], Sketch::new(square), stuff::SHEET);
    // the railing round its foot, eight lengths of it
    for k in 0..8 {
        let (a, b) = (round(1.0, k as f32 / 8.0), round(1.0, (k + 1) as f32 / 8.0));
        let side = askew(square, a, b);
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        let mut f = Sketch::new(side);
        for j in 0..5 {
            f.post((long * j as f32 / 5.0, 0.0), [0.0, 1.12], [0.012, 0.01], 4, iron);
        }
        for v in [0.16, 1.0] {
            f.boxed([0.0, long], [v, v + 0.025], [-0.012, 0.012], iron);
        }
        works.thing(side, [0.0, long], [0.0, 1.1], [-0.02, 0.02], f, stuff::RAILING);
    }
}

/// The space of something standing by itself at `at`, facing the way the Market Hall's front does.
fn facing_out(at: (f32, f32), y: f32) -> Frame {
    let out = Vec3::new(0.752, 0.0, -0.659);
    Frame { origin: Vec3::new(at.0, y, at.1), along: Vec3::Y.cross(out), out }
}
