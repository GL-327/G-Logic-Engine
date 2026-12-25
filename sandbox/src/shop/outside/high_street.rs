//! The High Street's buildings one by one, from the clock to the ring road: what each is built of, its windows floor by floor, and
//! whose name's over the shop. HIGH-STREET.md says where each of these comes from, and which are guesses.

use super::fascias::Hand;
use super::shopfronts::{Shop, Style, SHOP};
use super::terrace::{Dress, Face, House, Roof, Row, Tiles, What, BLANK};
use super::trades::Trade;
use super::windows::{Bay, Glazing, Head, Plan, Window};
use super::works::Facing::{self, Brick, Pale, Panels, Render, Smooth, Stone};

const WHITE: u32 = 0xe9e7df;
const SILL: u32 = 0xaaa392;
const BLACK: u32 = 0x1c1d20;

const fn sash(wide: f32, tall: f32, across: usize, up: usize) -> Window {
    Window { size: (wide, tall), glazing: Glazing::Sash(across, up), joinery: WHITE, head: Head::Plain, sill: Some(SILL) }
}

const fn lights(wide: f32, tall: f32, count: usize, top: f32) -> Window {
    Window { size: (wide, tall), glazing: Glazing::Lights(count, top), joinery: WHITE, head: Head::Plain, sill: Some(SILL) }
}

const fn small(wide: f32, tall: f32, count: usize, across: usize, up: usize) -> Window {
    Window { size: (wide, tall), glazing: Glazing::Small(count, across, up), joinery: WHITE, head: Head::Plain, sill: Some(SILL) }
}

impl Window {
    const fn over(self, head: Head) -> Window {
        Window { head, ..self }
    }

    const fn framed(self, joinery: u32) -> Window {
        Window { joinery, ..self }
    }

    const fn silled(self, sill: u32) -> Window {
        Window { sill: Some(sill), ..self }
    }
}

const fn row(up: f32, at: &'static [f32], window: Window) -> Row<'static> {
    Row { up, at, what: What::Window(window) }
}

const fn bays(up: f32, at: &'static [f32], bay: Bay) -> Row<'static> {
    Row { up, at, what: What::Bay(bay) }
}

/// A white wooden bay with a lead roof, canted.
const BAY: Bay = Bay { plan: Plan::Canted, wide: 2.3, deep: 0.62, tall: 2.6, storeys: &[(0.55, 2.35)], glazing: Glazing::Sash(1, 1), joinery: WHITE, panels: Smooth(0xe4e1d8), roof: (0x6b7078, 0.5) };

/// How high the first floor's sills are in most of the taller ones.
const FIRST: f32 = 4.55;

const GUTTERED: Roof = Roof::Lead(0.55);

#[rustfmt::skip]
pub const HOUSES: &[House] = &[
    // the north-east side, from the clock
    House { id: 200186314, floors: &[3.8, 7.3, 10.8], back: Render(0xcfc6ae), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Render(0xd9cfb4),
            rows: &[row(4.6, &[2.5, 6.6], sash(1.5, 1.75, 4, 2).over(Head::Bricks(0x8f4434)).silled(0x8f4434)), row(8.1, &[2.5, 6.6], sash(1.4, 1.35, 4, 2).over(Head::Bricks(0x8f4434)).silled(0x8f4434))],
            dress: &[Dress::Cornice { up: 10.15, tall: 0.22, proud: 0.16, stone: 0x9a4a3a, teeth: 0.0 }],
            shops: &[Shop { name: "Zen Nails Spa", hand: Hand::Serif, sign: 0x23272e, frames: 0x23272e, style: Style::Timber, way: 1.5, back: 1.0, head: [2.8, 3.65], trade: Trade::Nails, ..SHOP }], ..BLANK },
    ] },
    // the old Burton's
    House { id: 200186217, floors: &[4.3, 8.5], back: Brick(0x7a4636), roof: Roof::Lead(0.9), stacks: &[], faces: &[
        Face { wall: Stone(0x8f8c84),
            rows: &[row(4.75, &[1.3, 18.9], small(0.75, 2.2, 1, 2, 4).framed(0x26282b)), row(4.75, &[4.1, 7.1, 10.1, 13.1, 16.1], small(1.5, 2.2, 2, 2, 4).framed(0x26282b))],
            dress: &[
                Dress::Piers { from: 4.4, to: 7.9, wide: 0.55, proud: 0.1, stone: Smooth(0x989488), at: &[2.55, 5.6, 8.6, 11.6, 14.6, 17.6] },
                Dress::Piers { from: 7.1, to: 7.75, wide: 1.3, proud: 0.05, stone: Smooth(0x85827a), at: &[4.1, 7.1, 10.1, 13.1, 16.1] },
                Dress::Raised { u: [4.0, 16.2], from: 8.5, to: 8.95 }, Dress::Raised { u: [8.2, 12.0], from: 8.95, to: 9.5 },
                Dress::Round { u: 10.1, up: 8.75, across: 1.0, stone: 0x7d7a72 }, Dress::Round { u: 5.7, up: 8.2, across: 0.75, stone: 0x7d7a72 }, Dress::Round { u: 14.5, up: 8.2, across: 0.75, stone: 0x7d7a72 },
                Dress::Panel { u: [0.2, 9.9], v: [3.5, 4.25], proud: 0.05, facing: Smooth(0xc9c6bc) },
                Dress::Panel { u: [12.0, 18.2], v: [3.5, 4.25], proud: 0.07, facing: Smooth(0x1c3f9e) },
                Dress::Words { text: "SHIPLEYS", u: 13.4, up: 3.68, tall: 0.4, hand: Hand::Bold, ink: 0xe8d9a0 },
            ],
            shops: &[
                Shop { name: "The Kervan", wide: 10.0, hand: Hand::Script, sign: 0x2c2c30, door: 0.84, way: 1.6, riser: (0.15, Smooth(0x2f4a3f)), head: [2.8, 3.5], trade: Trade::Restaurant, ..SHOP },
                Shop { name: "GAMING    SLOTS", wide: 10.3, hand: Hand::Bold, sign: 0x1c3f9e, ink: 0xe8d9a0, frames: 0x1c3f9e, style: Style::Timber, way: 1.6, back: 0.8, riser: (0.6, Smooth(0x1c3f9e)), head: [2.8, 3.5], trade: Trade::Amusements, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186265, floors: &[3.7, 7.35, 11.15], back: Brick(0x7a4032), roof: GUTTERED, stacks: &[(8.8, 3.2, 1.6)], faces: &[
        Face { span: [0.0, 8.8], wall: Brick(0x8c3f2f),
            rows: &[row(FIRST, &[1.5, 4.4, 7.3], sash(1.1, 1.85, 2, 2).over(Head::Splayed(0xcfc8b4))), row(8.1, &[1.5, 4.4, 7.3], sash(1.1, 1.5, 2, 2).over(Head::Splayed(0xcfc8b4)))],
            dress: &[Dress::Band { up: 10.6, tall: 0.18, proud: 0.08, stone: 0xb8b09c }],
            shops: &[Shop { name: "Oxfam", hand: Hand::Bold, sign: 0x5b8f22, door: 0.86, trade: Trade::Charity, hangs: true, ..SHOP }], ..BLANK },
        Face { span: [8.8, 99.0], wall: Render(0xe4ddc8),
            rows: &[row(FIRST, &[1.6, 4.4, 7.3, 10.1], sash(1.05, 1.8, 3, 2).over(Head::Bricks(0x8c3f2f)).silled(0x8c3f2f)), row(8.1, &[1.6, 4.4, 7.3, 10.1], sash(1.05, 1.45, 3, 2).over(Head::Bricks(0x8c3f2f)).silled(0x8c3f2f))],
            dress: &[],
            shops: &[
                Shop { name: "POST OFFICE", wide: 8.0, hand: Hand::Bold, sign: 0xffffff, ink: 0xd4151b, frames: 0xb8191e, door: 0.7, way: 1.5, trade: Trade::Cards, hangs: true, ..SHOP },
                Shop { name: "HOME TOWN", under: "BARBER SHOP", wide: 3.7, hand: Hand::Bold, sign: 0xf2f2f0, ink: 0x2b2b2e, door: 0.25, trade: Trade::Barber, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186253, floors: &[3.75, 7.5, 11.1], back: Brick(0x9a4a36), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Brick(0xa24a35),
            rows: &[bays(4.35, &[2.2], Bay { wide: 1.9, ..BAY }), bays(4.35, &[6.2], Bay { wide: 2.7, ..BAY }), row(8.25, &[1.6, 4.4, 7.2], sash(1.0, 1.5, 3, 2).over(Head::Keyed(0xe2ddd0)))],
            dress: &[Dress::Band { up: 7.55, tall: 0.2, proud: 0.05, stone: 0xcfc8b8 }],
            shops: &[Shop { name: "DISCOVER U", under: "Working For Disability, Not Against It", hand: Hand::Sans, sign: 0x22358f, frames: 0xe9e9e6, way: 1.7, back: 0.7, riser: (0.05, Smooth(0x77736c)), trade: Trade::Charity, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186317, floors: &[3.5, 6.7, 9.5], back: Brick(0x6e4334), roof: Roof::Ridge { deep: 6.4, up: 2.6, tiles: Tiles::Slate(0x565b66) }, stacks: &[(7.0, 3.2, 3.0)], faces: &[
        Face { span: [0.0, 2.2], wall: Brick(0x6e4334),
            rows: &[Row { up: 0.0, at: &[1.1], what: What::Way { size: (1.5, 2.7), rise: 0.7, stone: 0xe2ded2 } }, row(4.25, &[1.1], sash(0.95, 1.7, 3, 2).over(Head::Splayed(0xe2ded2))), row(7.4, &[1.1], sash(0.9, 1.1, 3, 2))], dress: &[], ..BLANK },
        Face { span: [2.2, 99.0], wall: Brick(0x6e4334),
            rows: &[row(4.25, &[1.9, 4.6], sash(0.95, 1.7, 3, 2).over(Head::Splayed(0xe2ded2))), bays(3.95, &[8.4], Bay { wide: 2.3, tall: 2.35, storeys: &[(0.45, 2.1)], ..BAY }), row(7.4, &[2.2, 5.8, 9.4], sash(0.9, 1.1, 3, 2))],
            dress: &[Dress::Clock { u: 6.1, up: 5.2, color: 0x17254a }],
            shops: &[
                Shop { name: "", wide: 4.6, sign: 0x3f4246, door: 0.2, head: [2.7, 3.35], ..SHOP },
                Shop { name: "W H PEPLOW & SON", under: "Jewellers and Silversmiths", wide: 7.0, hand: Hand::Serif, sign: 0x5c6b66, ink: 0xe9e6da, frames: 0x5c6b66, style: Style::Timber, back: 0.7, riser: (0.7, Smooth(0x5c6b66)), head: [2.7, 3.35], trade: Trade::Jeweller, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186303, floors: &[3.9, 7.3, 10.5, 12.5], back: Render(0xdedbd2), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Render(0xeceae2),
            rows: &[bays(4.3, &[3.05], Bay { plan: Plan::Bow, wide: 3.7, deep: 0.8, tall: 5.9, storeys: &[(0.6, 2.6), (3.65, 5.4)], glazing: Glazing::Lights(1, 0.25), roof: (0x6b7078, 0.25), ..BAY }), row(10.95, &[1.4, 3.05, 4.7], sash(0.75, 0.85, 1, 1))],
            dress: &[
                Dress::Band { up: 7.35, tall: 0.24, proud: 0.09, stone: 0xf0eee6 }, Dress::Cornice { up: 10.2, tall: 0.35, proud: 0.3, stone: 0xf0eee6, teeth: 0.22 },
                Dress::Piers { from: 4.1, to: 12.0, wide: 0.42, proud: 0.09, stone: Smooth(0xf0eee6), at: &[0.25, 5.85] }, Dress::Cornice { up: 12.1, tall: 0.3, proud: 0.22, stone: 0xf0eee6, teeth: 0.0 },
                Dress::Gable { u: [2.0, 4.1], up: 12.5, rise: 0.75, deep: 0.35, facing: Render(0xeceae2), tiles: Tiles::Slate(0x565b66), light: (0.0, 0.0) },
            ],
            shops: &[Shop { name: "Stephen Allen", under: "MENSWEAR", hand: Hand::Serif, sign: 0x151515, frames: 0x151515, door: 0.86, riser: (0.45, Smooth(0x1b1b1d)), trade: Trade::Clothes, blind: Some((0x1a1a1c, 0x26262a)), ..SHOP }], ..BLANK },
    ] },
    House { id: 200186293, floors: &[4.0, 7.9, 12.0], back: Brick(0xa8553a), roof: Roof::Ridge { deep: 6.3, up: 2.6, tiles: Tiles::Slate(0x50555f) }, stacks: &[(0.7, 3.2, 3.6), (11.3, 3.2, 3.6)], faces: &[
        Face { wall: Pale(0xc9ac73),
            rows: &[
                bays(4.25, &[2.4, 9.6], Bay { wide: 2.9, deep: 0.75, tall: 6.9, storeys: &[(0.6, 2.75), (3.95, 5.95)], panels: Smooth(0xd9c9a4), roof: (0x5c6068, 0.6), ..BAY }),
                row(4.9, &[6.0], sash(1.15, 2.2, 1, 1).over(Head::Round(0xd9c9a4))), row(8.4, &[6.0], sash(1.15, 2.1, 1, 1).over(Head::Round(0xd9c9a4))),
            ],
            dress: &[
                Dress::Band { up: 5.6, tall: 0.15, proud: 0.012, stone: 0xa8553a }, Dress::Band { up: 7.55, tall: 0.3, proud: 0.05, stone: 0xa8553a }, Dress::Band { up: 9.2, tall: 0.15, proud: 0.012, stone: 0xa8553a },
                Dress::Cornice { up: 11.45, tall: 0.5, proud: 0.38, stone: 0xd9c9a4, teeth: 0.3 },
                Dress::Gable { u: [4.7, 7.3], up: 12.0, rise: 2.1, deep: 3.0, facing: Pale(0xc9ac73), tiles: Tiles::Slate(0x50555f), light: (0.8, 0.9) },
            ],
            shops: &[Shop { name: "Rio's", under: "PIRI PIRI", hand: Hand::Slab, sign: 0xf2f0ea, ink: 0xc8371f, frames: 0x12484a, style: Style::Timber, way: 1.7, back: 1.0, riser: (0.7, Smooth(0x12484a)), head: [2.9, 3.75], trade: Trade::Restaurant, hangs: true, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186290, floors: &[4.2, 8.4], back: Brick(0x8f4a34), roof: Roof::Lead(0.6), stacks: &[], faces: &[
        Face { span: [0.0, 9.9], wall: Brick(0xa8502f), rows: &[row(5.3, &[4.95], lights(8.3, 1.9, 6, 0.26))],
            dress: &[Dress::Band { up: 7.6, tall: 0.16, proud: 0.05, stone: 0xcbb993 }, Dress::Piers { from: 0.2, to: 7.6, wide: 0.3, proud: 0.035, stone: Smooth(0xcbb993), at: &[0.18, 9.72] }],
            shops: &[Shop { name: "coffee stop", hand: Hand::Bold, sign: 0xc23a5c, style: Style::Arches(3), riser: (0.6, Smooth(0xcbb993)), head: [3.3, 4.3], trade: Trade::Charity, blind: Some((0x1c2f6e, 0x1c2f6e)), ..SHOP }], ..BLANK },
        Face { span: [9.9, 99.0], wall: Render(0xefece4), rows: &[row(5.1, &[1.95], sash(1.1, 1.9, 3, 2).over(Head::Hood(0xe4e0d4)))], dress: &[],
            shops: &[Shop { name: "STOURBRIDGE GADGETS", under: "& VAPE HOUSE LTD", hand: Hand::Bold, sign: 0xc8161d, door: 0.8, head: [2.8, 3.6], trade: Trade::Phones, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186212, floors: &[3.9, 8.3], back: Brick(0x93704f), roof: Roof::Ridge { deep: 8.0, up: 3.5, tiles: Tiles::Clay(0x6a4a3a) }, stacks: &[], faces: &[
        Face { wall: Pale(0xa3805a),
            rows: &[bays(4.45, &[2.0, 5.55, 9.1], Bay { plan: Plan::Square, wide: 2.0, deep: 0.45, tall: 2.5, storeys: &[(0.75, 2.2)], glazing: Glazing::Small(2, 2, 3), joinery: 0x3a2a20, panels: Brick(0x9a4a34), roof: (0x3a2a20, 0.2) })],
            dress: &[Dress::Band { up: 4.05, tall: 0.22, proud: 0.02, stone: 0x9a4a34 }, Dress::Gable { u: [3.3, 7.8], up: 8.3, rise: 2.6, deep: 4.0, facing: Render(0xe6e2d8), tiles: Tiles::Clay(0x6a4a3a), light: (0.0, 0.0) }],
            shops: &[Shop { sign: 0xc9cbc8, frames: 0xb9bbb9, way: 1.8, back: 0.35, riser: (0.1, Pale(0xa3805a)), head: [2.8, 3.7], ..SHOP }], ..BLANK },
    ] },
    House { id: 200186322, floors: &[3.9, 7.7], back: Render(0xcfc8b6), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Render(0xddd6c2),
            rows: &[bays(4.5, &[1.7], Bay { plan: Plan::Square, wide: 1.5, deep: 0.45, tall: 2.0, storeys: &[(0.4, 1.8)], glazing: Glazing::Lights(2, 0.0), ..BAY }), row(4.95, &[5.0, 8.2], lights(1.9, 1.35, 3, 0.0))], dress: &[],
            shops: &[Shop { name: "STARBUCKS", hand: Hand::Bold, sign: 0x1e4f3b, frames: 0x1d1f20, way: 1.6, back: 0.6, riser: (0.06, Smooth(0x3a3a3a)), head: [2.9, 3.75], trade: Trade::Cafe, hangs: true, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186215, floors: &[3.8, 7.5], back: Brick(0x8a4e38), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Brick(0x96543c), rows: &[row(4.75, &[2.0, 5.7, 9.7, 13.4], lights(1.7, 1.4, 2, 0.28))], dress: &[Dress::Band { up: 7.0, tall: 0.2, proud: 0.04, stone: 0xbfb8a6 }],
            shops: &[
                Shop { name: "TUI", under: "HOLIDAY STORE", wide: 7.7, hand: Hand::Bold, sign: 0xa9d3ec, ink: 0xe2262e, frames: 0xd8dadc, door: 0.88, riser: (0.25, Smooth(0x9a9a98)), trade: Trade::Office, hangs: true, ..SHOP },
                Shop { name: "YORKSHIRE", under: "BUILDING SOCIETY", wide: 7.7, hand: Hand::Bold, sign: 0xe9ebee, ink: 0x1f9a55, frames: 0xe4e6e8, door: 0.88, riser: (0.4, Smooth(0x1f9a55)), trade: Trade::Bank, hangs: true, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 150398064, floors: &[3.6, 6.6], back: Brick(0x85503c), roof: Roof::Ridge { deep: 6.0, up: 1.9, tiles: Tiles::Clay(0x6f4a3c) }, stacks: &[(6.0, 3.0, 2.6)], faces: &[
        Face { wall: Brick(0x8f523c), rows: &[row(4.35, &[1.5, 4.5, 7.4, 10.4], sash(1.0, 1.45, 1, 1).over(Head::Bricks(0xa0583c)))], dress: &[],
            shops: &[
                Shop { name: "ULTIMATE VAPE LOUNGE", wide: 3.0, hand: Hand::Bold, door: 0.78, trade: Trade::Phones, ..SHOP },
                Shop { name: "HEARING CENTRE", under: "STOURBRIDGE", wide: 3.0, sign: 0xe8ecef, ink: 0x2a4a6a, frames: 0xe4e6e8, door: 0.22, trade: Trade::Office, ..SHOP },
                Shop { name: "T. H. BAKER", under: "FAMILY JEWELLERS EST. 1888", wide: 5.9, hand: Hand::Serif, sign: 0x1b2130, ink: 0xd9b36a, frames: 0x1b2130, style: Style::Splayed, way: 1.3, back: 1.6, riser: (0.55, Smooth(0x1b2130)), trade: Trade::Jeweller, ..SHOP },
            ], ..BLANK },
    ] },
    // the old post office
    House { id: 150398040, floors: &[4.3, 8.8], back: Brick(0x9a4630), roof: Roof::Ridge { deep: 9.5, up: 2.0, tiles: Tiles::Slate(0x565b66) }, stacks: &[(0.7, 4.7, 2.8)], faces: &[
        Face { wall: Brick(0xa63a26),
            rows: &[
                Row { up: 0.0, at: &[1.25, 9.85], what: What::Door { size: (1.3, 2.9), color: 0x7a1f1c, head: Head::Pediment(0xb8593c) } },
                row(1.15, &[3.55, 5.55, 7.55], sash(1.35, 2.5, 1, 1).over(Head::Round(0xb8593c)).silled(0xb8593c)),
                row(4.95, &[1.6, 4.75, 6.35, 9.5], sash(1.05, 2.4, 1, 1).over(Head::Moulded(0xb8593c)).silled(0xb8593c)),
            ],
            dress: &[
                Dress::Band { up: 0.75, tall: 0.18, proud: 0.05, stone: 0xb8593c }, Dress::Cornice { up: 4.1, tall: 0.35, proud: 0.2, stone: 0xb8593c, teeth: 0.0 }, Dress::Cornice { up: 8.25, tall: 0.5, proud: 0.32, stone: 0xb8593c, teeth: 0.3 },
                Dress::Piers { from: 4.45, to: 8.25, wide: 0.42, proud: 0.09, stone: Smooth(0xb8593c), at: &[0.25, 3.0, 8.1, 10.85] },
                Dress::Gable { u: [0.2, 3.0], up: 8.75, rise: 2.0, deep: 2.6, facing: Brick(0xa63a26), tiles: Tiles::Slate(0x565b66), light: (1.0, 1.0) }, Dress::Gable { u: [8.1, 10.9], up: 8.75, rise: 2.0, deep: 2.6, facing: Brick(0xa63a26), tiles: Tiles::Slate(0x565b66), light: (1.0, 1.0) },
                Dress::Balustrade { u: [3.0, 8.1], up: 8.78, tall: 0.75, stone: 0xb8593c, at: &[3.2, 5.55, 7.9], urns: false },
            ], ..BLANK },
        Face { side: 1, wall: Brick(0xa63a26), rows: &[row(4.95, &[2.2], sash(1.05, 2.2, 1, 1).over(Head::Moulded(0xb8593c)).silled(0xb8593c))], dress: &[Dress::Band { up: 4.1, tall: 0.35, proud: 0.1, stone: 0xb8593c }, Dress::Band { up: 8.25, tall: 0.5, proud: 0.2, stone: 0xb8593c }], ..BLANK },
    ] },
    House { id: 150398108, floors: &[4.0, 8.3], back: Brick(0x7d4a38), roof: GUTTERED, stacks: &[], faces: &[
        Face { side: 1, wall: Panels(0x8a8d8e), rows: &[], dress: &[Dress::Panel { u: [0.0, 8.1], v: [3.6, 4.1], proud: 0.03, facing: Smooth(0x1a1b1d) }],
            shops: &[Shop { name: "GREGGS", hand: Hand::Bold, sign: 0x0d3b7a, frames: 0x1d2c4a, door: 0.32, way: 1.5, back: 0.3, riser: (0.1, Smooth(0x3a3a3c)), head: [2.8, 3.6], trade: Trade::Bakery, hangs: true, ..SHOP }], ..BLANK },
    ] },
    House { id: 150398109, floors: &[3.8, 7.8], back: Brick(0x93482c), roof: Roof::Lead(0.7), stacks: &[(1.0, 4.0, 1.8)], faces: &[
        Face { wall: Brick(0xa4502f), rows: &[row(4.6, &[1.6, 4.25, 6.9, 9.55], lights(1.6, 1.7, 3, 0.3).over(Head::Pediment(0xd8cdb0)).silled(0xd8cdb0))], dress: &[Dress::Band { up: 7.3, tall: 0.2, proud: 0.05, stone: 0xb8ad94 }],
            shops: &[Shop { name: "RE/MAX", under: "PRIME ESTATES", hand: Hand::Bold, sign: 0x1a4a9c, frames: 0xe4e6e8, way: 1.2, trade: Trade::Office, hangs: true, ..SHOP }], ..BLANK },
    ] },
    House { id: 27853390, floors: &[4.0, 8.0], back: Brick(0x8f5038), roof: Roof::Ridge { deep: 11.0, up: 2.7, tiles: Tiles::Clay(0x6a4632) }, stacks: &[], faces: &[
        Face { wall: Brick(0xa3573c),
            rows: &[bays(4.5, &[3.3, 9.9, 16.5, 23.1], Bay { plan: Plan::Canted, wide: 2.2, deep: 0.55, tall: 2.3, storeys: &[(0.6, 2.0)], glazing: Glazing::Lights(2, 0.0), joinery: 0x9fc0a8, panels: Smooth(0x9fc0a8), roof: (0x6a4632, 0.9) })],
            dress: &[
                Dress::Band { up: 4.15, tall: 0.3, proud: 0.02, stone: 0xcdb48c }, Dress::Band { up: 7.15, tall: 0.3, proud: 0.02, stone: 0xcdb48c },
                Dress::Piers { from: 0.1, to: 2.85, wide: 0.55, proud: 0.12, stone: Brick(0xa3573c), at: &[0.3, 6.6, 13.2, 19.8, 26.1] },
            ],
            shops: &[Shop { name: "B&M", under: "Welcome to bm", hand: Hand::Slab, sign: 0x1b2f8c, frames: 0x1b2f8c, door: 0.42, way: 2.6, back: 0.3, riser: (0.45, Brick(0xa3573c)), head: [2.9, 3.85], trade: Trade::Variety, ..SHOP }], ..BLANK },
        Face { side: 1, wall: Brick(0xa3573c), rows: &[], dress: &[], ..BLANK },
        Face { side: 2, wall: Brick(0xa3573c), rows: &[], dress: &[], ..BLANK },
    ] },
    House { id: 200186226, floors: &[3.7, 6.3, 8.7], back: Brick(0x74452f), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Brick(0x7d4a38), rows: &[row(4.35, &[1.3], small(0.8, 3.7, 1, 1, 4).over(Head::Moulded(0xf0eee6)))], dress: &[],
            shops: &[Shop { sign: 0xd8d2c6, door: 0.5, way: 0.0, back: 0.0, frames: 0xe4e2dc, riser: (0.25, Smooth(0x55524c)), trade: Trade::Through, ..SHOP }], ..BLANK },
        Face { side: 1, wall: Brick(0x7d4a38), rows: &[row(4.35, &[2.2, 5.6], small(0.8, 3.7, 1, 1, 4).over(Head::Moulded(0xf0eee6)))], dress: &[],
            shops: &[Shop { name: "PURE", hand: Hand::Bold, sign: 0xd8d2c6, frames: 0xe4e2dc, way: 1.5, riser: (0.25, Smooth(0x55524c)), trade: Trade::Clothes, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186229, floors: &[3.55, 6.5, 9.2], back: Brick(0x7d4a38), roof: Roof::Ridge { deep: 6.6, up: 2.1, tiles: Tiles::Clay(0x74483a) }, stacks: &[(4.6, 3.2, 3.4)], faces: &[
        Face { span: [0.0, 4.6], wall: Render(0xece8dc), rows: &[row(4.25, &[2.2], sash(1.15, 1.75, 3, 2).over(Head::Lintel(0xe4e0d4))), row(7.1, &[2.2], sash(1.1, 1.35, 3, 2))], dress: &[],
            shops: &[Shop { name: "MAX", under: "THE PHOTO EXPERTS", hand: Hand::Bold, sign: 0x15439b, frames: 0xe4e6e8, door: 0.8, trade: Trade::Phones, ..SHOP }], ..BLANK },
        Face { span: [4.6, 99.0], wall: Render(0xf0eee6), rows: &[row(4.25, &[2.2], lights(1.15, 1.75, 1, 0.3).framed(0x2b2d30)), row(7.1, &[2.2], lights(1.1, 1.35, 1, 0.3).framed(0x2b2d30))], dress: &[],
            shops: &[Shop { name: "BUTTERFINGERS", under: "Deli & Outside Catering", hand: Hand::Bold, sign: 0x1c1c1c, door: 0.8, trade: Trade::Takeaway, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186321, floors: &[3.7, 7.1, 10.3], back: Brick(0x7d3a2a), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Brick(0x8f3f2c), rows: &[row(4.55, &[1.4, 3.6], lights(1.05, 1.6, 1, 0.3)), row(7.85, &[1.4, 3.6], lights(1.05, 1.45, 1, 0.3))], dress: &[],
            shops: &[Shop { sign: 0xb08a5a, frames: 0xe8e8e6, way: 1.5, back: 0.3, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186218, floors: &[3.75, 7.2, 10.5], back: Render(0xb8b09a), roof: Roof::Lead(0.6), stacks: &[(4.6, 5.0, 1.4)], faces: &[
        Face { wall: Render(0xcfc6ad), rows: &[row(4.6, &[2.5], lights(2.7, 1.6, 3, 0.3)), row(8.0, &[2.5], lights(1.9, 1.35, 2, 0.3))],
            dress: &[Dress::Cornice { up: 9.75, tall: 0.45, proud: 0.32, stone: 0xd4ccb6, teeth: 0.0 }, Dress::Band { up: 7.3, tall: 0.14, proud: 0.05, stone: 0xd4ccb6 }],
            shops: &[Shop { name: "PIZZA TOWN", hand: Hand::Slab, sign: 0x151515, ink: 0xd61f26, door: 0.84, trade: Trade::Takeaway, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186220, floors: &[3.7, 7.1, 10.3], back: Brick(0x7d4a38), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Render(0xeeeeea), rows: &[row(4.5, &[2.05], lights(1.7, 1.7, 2, 0.0)), row(7.85, &[2.05], lights(1.7, 1.45, 2, 0.0))], dress: &[],
            shops: &[Shop { name: "UNIVERSAL TAILOR", under: "ALTERATIONS & REPAIRS", hand: Hand::Bold, sign: 0x151515, door: 0.2, trade: Trade::Clothes, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186318, floors: &[3.95, 7.5], back: Brick(0x8a5040), roof: Roof::Lead(0.7), stacks: &[], faces: &[
        Face { wall: Smooth(0xe6e0cf),
            rows: &[bays(4.35, &[1.55, 4.1, 6.65], Bay { plan: Plan::Bow, wide: 1.75, deep: 0.4, tall: 2.2, storeys: &[(0.25, 1.95)], glazing: Glazing::Small(1, 2, 4), joinery: BLACK, panels: Smooth(0x26272a), roof: (0x26272a, 0.12) })],
            dress: &[Dress::Piers { from: 4.0, to: 6.8, wide: 0.45, proud: 0.12, stone: Smooth(0xeae5d6), at: &[0.25, 2.82, 5.38, 7.95] }, Dress::Cornice { up: 6.75, tall: 0.45, proud: 0.35, stone: 0xeae5d6, teeth: 0.4 }],
            shops: &[Shop { name: "ODORE", under: "italian restaurant", hand: Hand::Serif, sign: 0xded2ae, ink: 0xb8892f, frames: 0x17181a, way: 1.6, back: 0.9, riser: (0.1, Smooth(0x17181a)), head: [2.9, 3.8], trade: Trade::Restaurant, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186266, floors: &[3.5, 6.1, 8.6], back: Render(0xdad8d0), roof: Roof::Ridge { deep: 7.8, up: 1.3, tiles: Tiles::Slate(0x5a5f69) }, stacks: &[(0.7, 3.9, 2.2)], faces: &[
        Face { wall: Render(0xeeece4), rows: &[row(4.05, &[1.6, 4.55, 7.5], sash(1.0, 1.55, 2, 2).silled(0x1d1e20)), row(6.65, &[1.6, 4.55, 7.5], sash(1.0, 1.25, 2, 2).silled(0x1d1e20))], dress: &[],
            shops: &[Shop { name: "Santander", hand: Hand::Sans, sign: 0xe1121a, frames: 0xd8dadc, door: 0.82, way: 1.5, trade: Trade::Bank, hangs: true, head: [2.65, 3.4], ..SHOP }], ..BLANK },
    ] },
    House { id: 200186225, floors: &[3.5, 6.1, 8.6], back: Render(0xdad8d0), roof: Roof::Ridge { deep: 6.6, up: 1.1, tiles: Tiles::Slate(0x5a5f69) }, stacks: &[], faces: &[
        Face { wall: Render(0xeeece4), rows: &[row(4.05, &[1.3, 3.45, 5.6], sash(0.95, 1.5, 2, 2).silled(0x1d1e20)), row(6.65, &[1.3, 3.45, 5.6], sash(0.95, 1.2, 2, 2).silled(0x1d1e20))], dress: &[],
            shops: &[
                Shop { name: "NEWS & BOOZE", under: "STOURBRIDGE", wide: 3.6, hand: Hand::Bold, sign: 0xc8202a, door: 0.76, trade: Trade::Food, head: [2.65, 3.4], ..SHOP },
                Shop { name: "Beauty by Rosy", wide: 3.3, hand: Hand::Script, sign: 0xf0dfe4, ink: 0x6a2a44, frames: 0xe8e6e0, door: 0.24, trade: Trade::Nails, head: [2.65, 3.4], ..SHOP },
            ], ..BLANK },
    ] },
    // the Stourbridge Lion and Bordeaux House, round the corner into Foster Street
    House { id: 150398055, floors: &[4.3, 9.5], back: Brick(0x96482c), roof: Roof::Lead(0.5), stacks: &[(9.0, 6.0, 2.0)], faces: &[
        Face { span: [0.0, 10.1], wall: Brick(0xb0522f), rows: &[row(5.1, &[1.9, 5.2, 8.3], lights(2.6, 2.4, 4, 0.27).silled(0xcda36a))],
            dress: &[
                Dress::Striped { from: 4.4, to: 9.0, wide: 0.6, stone: 0xcda36a, at: &[0.3, 3.55, 6.75, 9.8] }, Dress::Cornice { up: 8.7, tall: 0.5, proud: 0.3, stone: 0xcda36a, teeth: 0.0 }, Dress::Panel { u: [3.9, 9.4], v: [7.95, 8.5], proud: 0.04, facing: Smooth(0xcda36a) },
                Dress::Balustrade { u: [3.4, 10.1], up: 9.55, tall: 0.95, stone: 0xcda36a, at: &[3.55, 6.75, 9.8], urns: true },
            ],
            shops: &[Shop { name: "THE STOURBRIDGE LION", under: "FREE HOUSE", hand: Hand::Slab, sign: 0x3a434b, frames: 0xb8842a, style: Style::Timber, door: 0.7, way: 1.7, back: 1.0, riser: (0.7, Smooth(0x1c1c1e)), head: [3.0, 3.95], trade: Trade::Bar, hangs: true, ..SHOP }], ..BLANK },
        Face { span: [10.1, 99.0], wall: Brick(0xb0522f), rows: &[row(5.1, &[2.0, 5.5], lights(2.7, 2.5, 4, 0.27).silled(0xcda36a))],
            dress: &[
                Dress::Striped { from: 4.4, to: 9.0, wide: 0.6, stone: 0xcda36a, at: &[0.3, 3.8, 7.3] }, Dress::Cornice { up: 8.7, tall: 0.5, proud: 0.3, stone: 0xcda36a, teeth: 0.0 }, Dress::Panel { u: [0.8, 6.9], v: [7.95, 8.5], proud: 0.04, facing: Smooth(0xcda36a) },
                Dress::Balustrade { u: [0.0, 7.6], up: 9.55, tall: 0.95, stone: 0xcda36a, at: &[0.3, 3.8, 7.3], urns: true },
            ],
            shops: &[Shop { name: "WEST BROMWICH", under: "BUILDING SOCIETY", hand: Hand::Bold, sign: 0x4b2a86, frames: 0x4b2a86, door: 0.92, riser: (0.35, Smooth(0xcda36a)), head: [3.0, 3.95], trade: Trade::Bank, ..SHOP }], ..BLANK },
        Face { side: 1, wall: Brick(0xb0522f), rows: &[row(5.1, &[3.05], lights(4.2, 2.6, 5, 0.27).silled(0xcda36a))],
            dress: &[
                Dress::Cornice { up: 8.7, tall: 0.5, proud: 0.3, stone: 0xcda36a, teeth: 0.0 }, Dress::Panel { u: [0.4, 5.7], v: [7.95, 8.5], proud: 0.05, facing: Smooth(0x4a3a30) }, Dress::Words { text: "BORDEAUX HOUSE", u: 1.05, up: 8.08, tall: 0.28, hand: Hand::Serif, ink: 0xd8c49a },
                Dress::Balustrade { u: [0.0, 6.1], up: 9.55, tall: 0.95, stone: 0xcda36a, at: &[0.3, 3.05, 5.8], urns: true },
            ],
            shops: &[Shop { sign: 0x4b2a86, frames: 0x4b2a86, way: 0.0, back: 0.0, riser: (0.35, Smooth(0xcda36a)), head: [3.0, 3.95], trade: Trade::Through, ..SHOP }], ..BLANK },
        Face { side: 2, wall: Brick(0xb0522f), rows: &[row(5.1, &[2.3, 6.6], lights(2.6, 2.4, 4, 0.27).silled(0xcda36a)), row(1.3, &[2.4], lights(1.7, 2.1, 2, 0.3).over(Head::Round(0xcda36a))), Row { up: 0.0, at: &[6.2], what: What::Door { size: (1.1, 2.7), color: 0x4b2a86, head: Head::Lintel(0xcda36a) } }],
            dress: &[
                Dress::Striped { from: 0.6, to: 9.0, wide: 0.6, stone: 0xcda36a, at: &[0.3, 4.45, 8.9] }, Dress::Cornice { up: 8.7, tall: 0.5, proud: 0.3, stone: 0xcda36a, teeth: 0.0 }, Dress::Band { up: 4.05, tall: 0.3, proud: 0.12, stone: 0xcda36a },
                Dress::Balustrade { u: [0.0, 10.4], up: 9.55, tall: 0.95, stone: 0xcda36a, at: &[0.3, 4.45, 8.9], urns: true },
            ], ..BLANK },
    ] },
    House { id: 150398020, floors: &[4.1, 7.7, 10.8], back: Brick(0x7d3626), roof: GUTTERED, stacks: &[], faces: &[
        // Foster Street, then the High Street
        Face { side: 0, rise: [0.0, 4.0], wall: Stone(0xddd2b8), rows: &[Row { up: 0.0, at: &[1.3], what: What::Door { size: (1.15, 2.7), color: 0x2a2320, head: Head::Lintel(0xe4dac2) } }, row(1.1, &[4.2], sash(1.3, 2.0, 2, 2)), row(1.1, &[6.8], sash(1.1, 2.0, 2, 2))], dress: &[], ..BLANK },
        Face { side: 0, rise: [4.0, 10.8], wall: Brick(0x8d3b28), rows: &[row(4.75, &[1.3, 4.2], sash(1.05, 2.0, 3, 2).over(Head::Splayed(0xe6e0d0))), row(8.2, &[1.3, 4.2], sash(1.0, 1.4, 3, 2).over(Head::Splayed(0xe6e0d0))), bays(4.2, &[6.7], Bay { wide: 2.2, tall: 2.9, storeys: &[(0.5, 2.6)], ..BAY })],
            dress: &[Dress::Cornice { up: 9.95, tall: 0.4, proud: 0.3, stone: 0xe0d6bc, teeth: 0.0 }, Dress::Band { up: 4.0, tall: 0.2, proud: 0.1, stone: 0xe0d6bc }], ..BLANK },
        Face { side: 1, rise: [0.0, 4.0], wall: Stone(0xddd2b8), rows: &[row(1.15, &[2.0, 4.95, 7.9], sash(1.35, 2.1, 2, 2).silled(0xd8ccb0))],
            dress: &[Dress::Band { up: 0.05, tall: 0.75, proud: 0.06, stone: 0xc9a08a }, Dress::Words { text: "BARCLAYS", u: 3.35, up: 3.42, tall: 0.36, hand: Hand::Sans, ink: 0x00a0dc }], ..BLANK },
        Face { side: 1, rise: [4.0, 10.8], wall: Brick(0x8d3b28), rows: &[row(4.75, &[2.0, 4.95, 7.9], sash(1.15, 2.2, 3, 2).over(Head::Keyed(0xf0ece0))), row(8.2, &[2.0, 4.95, 7.9], sash(1.1, 1.4, 3, 2).over(Head::Splayed(0xf0ece0)))],
            dress: &[Dress::Cornice { up: 9.95, tall: 0.4, proud: 0.3, stone: 0xe0d6bc, teeth: 0.0 }, Dress::Band { up: 4.0, tall: 0.2, proud: 0.1, stone: 0xe0d6bc }, Dress::Raised { u: [0.0, 1.0], from: 10.8, to: 11.5 }, Dress::Raised { u: [8.9, 9.9], from: 10.8, to: 11.5 }], ..BLANK },
    ] },
    House { id: 200186219, floors: &[3.9, 8.3], back: Brick(0x7a4a3a), roof: Roof::Lead(0.6), stacks: &[], faces: &[
        Face { side: 2, wall: Render(0x8b927c), rows: &[row(4.9, &[1.5, 3.9, 6.2, 8.6], lights(1.3, 1.9, 2, 0.28).over(Head::Moulded(0xd8cfb4)).silled(0xd8cfb4))],
            dress: &[Dress::Piers { from: 4.0, to: 7.6, wide: 0.35, proud: 0.08, stone: Smooth(0xd8cfb4), at: &[0.2, 2.7, 5.05, 7.4, 9.85] }, Dress::Cornice { up: 7.55, tall: 0.6, proud: 0.42, stone: 0xd8cfb4, teeth: 0.0 }],
            shops: &[Shop { name: "Surantha", under: "PATISSERIE", hand: Hand::Script, sign: 0xffffff, ink: 0x8a1f24, frames: 0x3a2320, door: 0.3, trade: Trade::Bakery, head: [2.8, 3.7], ..SHOP }], ..BLANK },
        Face { side: 0, wall: Render(0x8b927c), rows: &[row(4.9, &[2.3], lights(1.3, 1.9, 2, 0.28).over(Head::Moulded(0xd8cfb4)))], dress: &[], ..BLANK },
        Face { side: 1, wall: Render(0x8b927c), rows: &[row(4.9, &[2.0], lights(1.3, 1.9, 2, 0.28).over(Head::Moulded(0xd8cfb4)))], dress: &[], ..BLANK },
    ] },
    House { id: 200186288, floors: &[3.7, 7.5], back: Brick(0x9a3f28), roof: Roof::Gables { ends: &[[0.0, 6.5]], up: 4.4, deep: 11.0, tiles: Tiles::Clay(0x6a4636) }, stacks: &[(6.0, 3.5, 3.6)], faces: &[
        Face { wall: Brick(0xb5452a), rows: &[row(4.6, &[1.9, 4.6], sash(1.15, 1.9, 1, 1).over(Head::Bricks(0xc8603c)))],
            dress: &[Dress::Panel { u: [2.35, 2.75], v: [8.0, 9.1], proud: 0.012, facing: Smooth(0x24272b) }, Dress::Panel { u: [3.05, 3.45], v: [8.3, 9.8], proud: 0.012, facing: Smooth(0x24272b) }, Dress::Panel { u: [3.75, 4.15], v: [8.0, 9.1], proud: 0.012, facing: Smooth(0x24272b) }],
            shops: &[
                Shop { name: "CROPPERS", under: "HAIR STYLISTS", wide: 3.2, hand: Hand::Sans, sign: 0xe6e6e4, ink: 0x333333, frames: 0xe4e4e2, door: 0.76, trade: Trade::Barber, ..SHOP },
                Shop { name: "1st CHOICE", under: "STORE", wide: 3.2, hand: Hand::Bold, sign: 0xc4161c, door: 0.24, trade: Trade::Food, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186316, floors: &[3.6, 7.1], back: Brick(0x75493a), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Brick(0x8a5a44), rows: &[row(4.5, &[2.2, 6.0], lights(2.7, 1.4, 3, 0.0))], dress: &[Dress::Band { up: 6.65, tall: 0.45, proud: 0.05, stone: 0xe6e4de }],
            shops: &[Shop { name: "THE EYE COLLECTIVE", hand: Hand::Light, sign: 0x2b2b2e, door: 0.8, trade: Trade::Optician, ..SHOP }], ..BLANK },
        Face { side: 1, wall: Brick(0x6d4436), rows: &[row(4.3, &[1.25], small(1.2, 2.0, 1, 2, 4))], dress: &[Dress::Band { up: 6.65, tall: 0.45, proud: 0.05, stone: 0xd8d4ca }],
            shops: &[Shop { sign: 0x1f4e9b, way: 0.0, back: 0.0, trade: Trade::Through, ..SHOP }], ..BLANK },
        Face { side: 2, wall: Brick(0x6d4436), rows: &[row(4.3, &[1.35], small(1.2, 2.0, 1, 2, 4))], dress: &[Dress::Band { up: 6.65, tall: 0.45, proud: 0.05, stone: 0xd8d4ca }],
            shops: &[Shop { name: "Taylors", hand: Hand::Bold, sign: 0x1f4e9b, way: 0.0, back: 0.0, trade: Trade::Through, ..SHOP }], ..BLANK },
        Face { side: 3, wall: Brick(0x6d4436), rows: &[], dress: &[Dress::Band { up: 6.65, tall: 0.45, proud: 0.05, stone: 0xd8d4ca }], shops: &[Shop { sign: 0x1f4e9b, way: 0.0, back: 0.0, trade: Trade::Through, ..SHOP }], ..BLANK },
        Face { side: 4, span: [0.0, 7.5], wall: Brick(0x6d4436), rows: &[row(4.3, &[1.4, 3.8, 6.2], small(1.2, 2.0, 1, 2, 4))], dress: &[Dress::Band { up: 6.65, tall: 0.45, proud: 0.05, stone: 0xd8d4ca }],
            shops: &[Shop { name: "Taylors", under: "ESTATE AGENTS", hand: Hand::Bold, sign: 0x1f4e9b, door: 0.3, trade: Trade::Office, ..SHOP }], ..BLANK },
        Face { side: 4, span: [7.5, 99.0], wall: Brick(0x6d4436), rows: &[row(4.3, &[1.4, 3.8, 6.2, 8.6, 11.0], small(1.2, 2.0, 1, 2, 4)), row(1.1, &[2.0, 5.5, 9.0], lights(2.0, 1.7, 3, 0.3))], dress: &[], ..BLANK },
    ] },
    // the south-west side, whose fronts run from the ring road's end towards the clock
    House { id: 200186236, floors: &[3.75, 7.1, 10.3], back: Brick(0x7a4636), roof: Roof::Lead(0.5), stacks: &[(33.0, 6.0, 2.4)], faces: &[
        Face { span: [0.0, 12.1], wall: Brick(0x8d4330), rows: &[row(FIRST, &[1.6, 4.55, 7.55, 10.5], sash(1.1, 1.8, 2, 2).over(Head::Splayed(0xcfc8b4))), row(7.85, &[1.6, 4.55, 7.55, 10.5], sash(1.1, 1.45, 2, 2).over(Head::Splayed(0xcfc8b4)))], dress: &[],
            shops: &[Shop { name: "CHILL & CHEERS", hand: Hand::Bold, sign: 0xc8161d, door: 0.6, way: 1.5, trade: Trade::Food, ..SHOP }], ..BLANK },
        Face { span: [12.1, 23.6], wall: Brick(0x8f4632), rows: &[bays(4.1, &[2.1, 5.75, 9.4], Bay { plan: Plan::Square, wide: 1.6, deep: 0.35, tall: 5.75, storeys: &[(0.6, 2.2), (3.6, 5.2)], glazing: Glazing::Lights(2, 0.0), joinery: BLACK, panels: Smooth(0x1f2022), roof: (0x1f2022, 0.05) })],
            dress: &[Dress::Band { up: 9.85, tall: 0.35, proud: 0.05, stone: 0xcfcabc }],
            shops: &[Shop { name: "Pepe's", under: "The Home of Flame Grilled Chicken", hand: Hand::Script, sign: 0xd8232a, frames: 0x1c1c1e, door: 0.86, way: 1.4, deep: 7.0, riser: (0.4, Brick(0x8f4632)), trade: Trade::Takeaway, hangs: true, ..SHOP }], ..BLANK },
        Face { span: [23.6, 99.0], wall: Brick(0x6b4a3c), rows: &[bays(4.3, &[2.2, 5.3], Bay { plan: Plan::Square, wide: 2.2, deep: 0.25, tall: 5.2, storeys: &[(0.4, 2.0), (3.3, 4.9)], glazing: Glazing::Lights(2, 0.0), joinery: 0x3a3a3c, panels: Smooth(0x3a3a3c), roof: (0x3a3a3c, 0.05) })], dress: &[],
            shops: &[Shop { sign: 0x333333, door: 0.75, deep: 4.2, riser: (0.9, Brick(0x6b4a3c)), trade: Trade::Office, ..SHOP }], ..BLANK },
        Face { side: 1, wall: Brick(0x9a4a34), rows: &[row(FIRST, &[1.45], sash(1.05, 1.8, 3, 2).over(Head::Bricks(0xa8583e))), row(7.85, &[1.45], sash(1.05, 1.45, 3, 2).over(Head::Bricks(0xa8583e)))], dress: &[Dress::Band { up: 4.3, tall: 0.18, proud: 0.05, stone: 0xcbc3ae }],
            shops: &[Shop { sign: 0xf1efe9, ink: 0x222222, frames: 0xe4e2dc, way: 0.0, back: 0.0, riser: (0.45, Smooth(0xcbb99a)), trade: Trade::Through, ..SHOP }], ..BLANK },
        Face { side: 2, wall: Brick(0x9a4a34), rows: &[], dress: &[Dress::Band { up: 4.3, tall: 0.18, proud: 0.05, stone: 0xcbc3ae }],
            shops: &[Shop { name: "Beauty Boost", hand: Hand::Bold, sign: 0xf1efe9, ink: 0x222222, frames: 0xe4e2dc, way: 0.0, back: 0.0, riser: (0.45, Smooth(0xcbb99a)), trade: Trade::Through, ..SHOP }], ..BLANK },
        Face { side: 3, wall: Brick(0x9a4a34), rows: &[], dress: &[Dress::Band { up: 4.3, tall: 0.18, proud: 0.05, stone: 0xcbc3ae }],
            shops: &[Shop { sign: 0xf1efe9, ink: 0x222222, frames: 0xe4e2dc, way: 0.0, back: 0.0, riser: (0.45, Smooth(0xcbb99a)), trade: Trade::Through, ..SHOP }], ..BLANK },
        Face { side: 4, span: [0.0, 8.6], wall: Brick(0x9a4a34), rows: &[row(FIRST, &[1.5, 4.4, 7.3], sash(1.05, 1.8, 3, 2).over(Head::Bricks(0xa8583e))), row(7.85, &[1.5, 4.4, 7.3], sash(1.05, 1.45, 3, 2).over(Head::Bricks(0xa8583e)))], dress: &[Dress::Band { up: 4.3, tall: 0.18, proud: 0.05, stone: 0xcbc3ae }],
            shops: &[Shop { name: "Beauty Boost", under: "Hair & Beauty Bar", hand: Hand::Bold, sign: 0xf1efe9, ink: 0x222222, frames: 0xe4e2dc, door: 0.4, deep: 4.6, riser: (0.45, Smooth(0xcbb99a)), trade: Trade::Nails, ..SHOP }], ..BLANK },
        Face { side: 4, span: [8.6, 99.0], wall: Brick(0x9a4a34), rows: &[row(FIRST, &[1.8, 4.3, 6.8], sash(1.05, 1.8, 1, 1)), row(7.85, &[1.8, 4.3, 6.8], sash(1.05, 1.45, 1, 1))], dress: &[],
            shops: &[Shop { name: "HELPING HANDS", under: "HOME CARE", hand: Hand::Sans, sign: 0xffffff, ink: 0x5a2a7a, frames: 0xe4e2dc, door: 0.8, deep: 6.0, trade: Trade::Office, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186211, floors: &[3.8, 7.5, 11.5], back: Brick(0x7a3a2c), roof: Roof::Lead(0.8), stacks: &[(8.0, 4.0, 1.6)], faces: &[
        Face { wall: Brick(0x7e2f25), rows: &[bays(4.2, &[2.35, 6.35], Bay { plan: Plan::Bow, wide: 2.9, deep: 0.7, tall: 6.3, storeys: &[(0.6, 2.7), (3.75, 5.6)], glazing: Glazing::Small(1, 3, 6), joinery: 0xd9d2bc, panels: Smooth(0xd2c6a6), roof: (0xb8ad90, 0.2) })],
            dress: &[Dress::Quoins { from: 4.0, to: 10.8, stone: 0xd2c6a6 }, Dress::Cornice { up: 10.75, tall: 0.45, proud: 0.35, stone: 0xd2c6a6, teeth: 0.0 }],
            shops: &[
                Shop { name: "JIMMY TRIMS", wide: 4.3, hand: Hand::Bold, sign: 0x1c1c1e, door: 0.78, trade: Trade::Barber, ..SHOP },
                Shop { name: "TT NAIL STUDIO", wide: 4.4, hand: Hand::Sans, sign: 0xffffff, ink: 0x222222, frames: 0xe6e4de, door: 0.22, trade: Trade::Nails, ..SHOP },
            ], ..BLANK },
    ] },
    // the Talbot
    House { id: 2026517, floors: &[3.65, 7.0, 9.9], back: Brick(0x7a4032), roof: Roof::Ridge { deep: 6.6, up: 1.3, tiles: Tiles::Clay(0x5a4038) }, stacks: &[(12.6, 4.6, 2.2)], faces: &[
        Face { wall: Brick(0x8a4030),
            rows: &[
                row(7.65, &[2.4, 6.6, 10.8, 14.9, 18.9], sash(1.0, 1.5, 3, 2).over(Head::Keyed(0xf0ece0)).silled(0xf0ece0)),
                bays(3.95, &[2.4, 10.8, 18.9], Bay { wide: 2.5, deep: 0.65, tall: 2.55, storeys: &[(0.4, 2.3)], ..BAY }),
                row(4.45, &[6.6, 14.9], sash(1.0, 1.85, 3, 2).over(Head::Keyed(0xf0ece0)).silled(0xf0ece0)),
                bays(0.55, &[2.4, 10.8, 18.9], Bay { wide: 2.9, deep: 0.4, tall: 2.75, storeys: &[(0.35, 2.35)], glazing: Glazing::Sash(2, 1), roof: (0xe4e1d8, 0.25), ..BAY }),
                Row { up: 0.0, at: &[6.6], what: What::Way { size: (3.4, 3.3), rise: 1.0, stone: 0xf0ece0 } },
                Row { up: 0.0, at: &[14.9], what: What::Door { size: (1.25, 2.75), color: 0x3a2320, head: Head::Hood(0xf0ece0) } },
            ],
            dress: &[
                Dress::Quoins { from: 0.3, to: 9.8, stone: 0xf0ece0 },
                Dress::Words { text: "THE", u: 8.2, up: 5.5, tall: 0.26, hand: Hand::Serif, ink: 0xd8a93a }, Dress::Words { text: "TALBOT", u: 7.95, up: 5.12, tall: 0.26, hand: Hand::Serif, ink: 0xd8a93a }, Dress::Words { text: "HOTEL", u: 8.05, up: 4.74, tall: 0.26, hand: Hand::Serif, ink: 0xd8a93a },
                Dress::Panel { u: [5.9, 7.3], v: [3.68, 4.2], proud: 0.09, facing: Smooth(0xf2f0e8) }, Dress::Words { text: "CAR PARK AT REAR", u: 6.0, up: 3.9, tall: 0.1, hand: Hand::Bold, ink: 0x1f5a34 },
            ], ..BLANK },
    ] },
    House { id: 200186231, floors: &[4.0, 8.2, 12.1], back: Render(0xc8bea8), roof: Roof::Ridge { deep: 8.0, up: 1.5, tiles: Tiles::Slate(0x565b66) }, stacks: &[(0.8, 4.0, 2.4), (15.5, 4.0, 2.6)], faces: &[
        Face { wall: Render(0xddd2bd), rows: &[
                row(4.95, &[1.7, 4.75, 7.8, 10.85, 13.9, 16.95, 20.0, 23.0], sash(1.15, 2.35, 2, 1).over(Head::Keyed(0xb5afa2))), row(8.95, &[1.7, 4.75, 7.8, 10.85, 13.9, 16.95, 20.0, 23.0], sash(1.05, 1.65, 2, 1).over(Head::Moulded(0xe6dcc8))),
            ],
            dress: &[Dress::Cornice { up: 11.55, tall: 0.4, proud: 0.42, stone: 0xe6dcc8, teeth: 0.55 }, Dress::Band { up: 8.3, tall: 0.18, proud: 0.05, stone: 0xe6dcc8 }],
            shops: &[
                Shop { name: "VICTORIA PASSAGE", wide: 5.5, hand: Hand::Serif, sign: 0xd9dcc6, ink: 0x333333, style: Style::Passage, head: [2.9, 3.75], trade: Trade::Through, ..SHOP },
                Shop { wide: 10.0, sign: 0xb9a48c, frames: 0xb8262a, style: Style::Timber, way: 1.2, back: 0.8, riser: (0.7, Smooth(0xb8262a)), head: [2.9, 3.75], ..SHOP },
                Shop { name: "nk", under: "PROPERTY", wide: 9.1, hand: Hand::Bold, sign: 0xffffff, ink: 0x1f2a44, frames: 0x17181a, door: 0.72, head: [2.9, 3.75], trade: Trade::Office, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186221, floors: &[4.4, 7.7, 10.2], back: Brick(0x7d4438), roof: Roof::Mansard { steep: 2.0, back: 1.0, tiles: Tiles::Slate(0x565b66), sides: 1 }, stacks: &[(9.6, 5.0, 3.4)], faces: &[
        Face { rise: [0.0, 4.4], wall: Stone(0xd9cbaa),
            rows: &[Row { up: 0.0, at: &[1.4], what: What::Door { size: (1.3, 2.7), color: 0x2a1c14, head: Head::Hood(0xe0d4b6) } }, row(1.15, &[3.9, 6.25, 8.6], lights(1.5, 2.35, 2, 0.0).framed(0x2b2d30).over(Head::Round(0xe0d4b6)).silled(0xe0d4b6))],
            dress: &[Dress::Cornice { up: 4.05, tall: 0.35, proud: 0.25, stone: 0xe0d4b6, teeth: 0.0 }, Dress::Words { text: "LLOYDS BANK", u: 3.9, up: 3.66, tall: 0.26, hand: Hand::Serif, ink: 0x0a6b4b }, Dress::Band { up: 0.05, tall: 0.7, proud: 0.06, stone: 0xbfae8c }], ..BLANK },
        Face { rise: [4.4, 10.2], wall: Brick(0x8b4a3f), rows: &[
                row(5.1, &[1.5, 8.8], sash(1.05, 1.9, 2, 2).over(Head::Moulded(0xe0d4b6))), row(5.1, &[3.95, 6.35], sash(1.05, 1.9, 2, 2).over(Head::Pediment(0xe0d4b6))), row(8.2, &[3.95, 6.35], sash(1.0, 1.35, 2, 2).over(Head::Moulded(0xe0d4b6))),
            ],
            dress: &[
                Dress::Quoins { from: 4.5, to: 9.7, stone: 0xe0d4b6 }, Dress::Cornice { up: 9.7, tall: 0.45, proud: 0.36, stone: 0xe0d4b6, teeth: 0.0 },
                Dress::Gable { u: [2.4, 7.9], up: 10.2, rise: 2.5, deep: 2.2, facing: Smooth(0xe0d4b6), tiles: Tiles::Slate(0x565b66), light: (0.0, 0.0) }, Dress::Round { u: 5.15, up: 11.1, across: 1.0, stone: 0xcfc09c },
                Dress::Dormers { at: &[1.3, 9.0], up: 10.35, back: 0.35, size: (0.85, 1.2), joinery: WHITE },
            ], ..BLANK },
    ] },
    House { id: 200186312, floors: &[4.1, 7.0, 9.2], back: Brick(0x93452c), roof: Roof::Ridge { deep: 6.8, up: 3.0, tiles: Tiles::Slate(0x565b66) }, stacks: &[(0.6, 3.4, 3.8)], faces: &[
        Face { rise: [0.0, 4.1], wall: Stone(0xd2ab7a), rows: &[Row { up: 0.0, at: &[1.05], what: What::Door { size: (1.1, 2.75), color: 0x1f3b2f, head: Head::Plain } }, row(0.85, &[2.75, 4.5, 6.25], lights(1.2, 2.3, 1, 0.3).framed(0x2b2d30).silled(0xd2ab7a))],
            dress: &[Dress::Cornice { up: 3.8, tall: 0.3, proud: 0.2, stone: 0xdab88a, teeth: 0.0 }, Dress::Words { text: "LLOYDS BANK", u: 2.35, up: 3.38, tall: 0.24, hand: Hand::Serif, ink: 0x1f3b2f }], ..BLANK },
        Face { rise: [4.1, 9.2], wall: Brick(0xa9482c), rows: &[row(4.8, &[1.65], lights(1.2, 1.95, 2, 0.0).over(Head::Round(0xd9b98c))), row(7.55, &[1.65], sash(0.95, 1.2, 1, 1)), bays(4.3, &[5.2], Bay { wide: 2.9, deep: 0.65, tall: 4.75, storeys: &[(0.5, 2.1), (3.0, 4.45)], glazing: Glazing::Small(2, 2, 3), ..BAY })],
            dress: &[Dress::Gable { u: [3.1, 7.3], up: 9.2, rise: 3.1, deep: 3.0, facing: Render(0xf0eee6), tiles: Tiles::Slate(0x565b66), light: (1.2, 1.1) }, Dress::Band { up: 7.05, tall: 0.14, proud: 0.04, stone: 0xd9b98c }], ..BLANK },
    ] },
    House { id: 200186222, floors: &[3.8, 6.9, 9.8], back: Brick(0x7d4836), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Brick(0x8b4f38), rows: &[row(4.6, &[2.5, 7.6], lights(2.9, 1.45, 3, 0.0)), row(7.65, &[2.5, 7.6], lights(2.9, 1.35, 3, 0.0))], dress: &[Dress::Band { up: 9.45, tall: 0.35, proud: 0.05, stone: 0xc9c4b6 }],
            shops: &[
                Shop { name: "POUND BAZAAR", wide: 5.3, hand: Hand::Bold, sign: 0x0f8a5f, ink: 0xf6e04a, door: 0.5, way: 1.6, back: 0.2, riser: (0.1, Smooth(0x55524c)), trade: Trade::Variety, ..SHOP },
                Shop { name: "YARIIKA", under: "SUSHI & RIAR WOK", wide: 4.8, hand: Hand::Bold, sign: 0x1c1c1e, ink: 0xf4f0e6, door: 0.8, trade: Trade::Takeaway, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186308, floors: &[3.7, 7.0], back: Brick(0x5f4236), roof: Roof::Mansard { steep: 2.7, back: 1.1, tiles: Tiles::Slate(0x56796c), sides: 1 }, stacks: &[], faces: &[
        Face { span: [0.0, 6.1], wall: Brick(0x6b4a3a), rows: &[row(4.55, &[1.1, 5.0], sash(1.0, 1.6, 2, 2)), bays(4.35, &[3.05], Bay { plan: Plan::Square, wide: 1.5, deep: 0.3, tall: 2.1, storeys: &[(0.3, 1.85)], glazing: Glazing::Sash(2, 1), ..BAY })],
            dress: &[Dress::Dormers { at: &[1.1, 3.05, 5.0], up: 7.25, back: 0.25, size: (0.95, 1.25), joinery: WHITE }],
            shops: &[Shop { name: "WILLIAM HILL", hand: Hand::Bold, sign: 0x12244a, ink: 0xf4ecc0, frames: 0x12244a, door: 0.16, back: 0.9, riser: (0.1, Smooth(0x3a3a3c)), trade: Trade::Amusements, hangs: true, ..SHOP }], ..BLANK },
        Face { span: [6.1, 99.0], wall: Brick(0x6b4a3a), rows: &[row(4.55, &[0.9, 4.9, 8.9], sash(1.0, 1.6, 2, 2)), bays(4.35, &[2.9, 6.9], Bay { plan: Plan::Square, wide: 1.5, deep: 0.3, tall: 2.1, storeys: &[(0.3, 1.85)], glazing: Glazing::Sash(2, 1), ..BAY })],
            dress: &[Dress::Dormers { at: &[0.9, 2.9, 4.9, 6.9, 8.9], up: 7.25, back: 0.25, size: (0.95, 1.25), joinery: WHITE }],
            shops: &[Shop { name: "Barnardo's", hand: Hand::Sans, sign: 0xf4f4f0, ink: 0x2b2b2b, frames: 0x2f7d46, way: 1.5, trade: Trade::Charity, hangs: true, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186283, floors: &[3.65, 6.95, 10.2], back: Render(0xd2cec2), roof: Roof::Ridge { deep: 5.5, up: 1.5, tiles: Tiles::Slate(0x565b66) }, stacks: &[(4.2, 2.8, 2.4)], faces: &[
        Face { wall: Render(0xe6e2d8), rows: &[row(4.4, &[1.4, 3.4], sash(0.95, 1.8, 2, 2).over(Head::Moulded(0xf0ede4))), row(7.7, &[1.4, 3.4], sash(0.9, 1.4, 2, 2).over(Head::Moulded(0xf0ede4)))],
            dress: &[Dress::Quoins { from: 3.8, to: 9.6, stone: 0xf0ede4 }, Dress::Cornice { up: 9.7, tall: 0.3, proud: 0.32, stone: 0xf0ede4, teeth: 0.4 }],
            shops: &[Shop { name: "GREEN HOUSE", under: "FLORIST", hand: Hand::Serif, sign: 0x2f5a3a, frames: 0x2f5a3a, style: Style::Timber, door: 0.78, riser: (0.5, Smooth(0x2f5a3a)), trade: Trade::Florist, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186250, floors: &[3.7, 7.6], back: Render(0xd2cec2), roof: Roof::Ridge { deep: 7.0, up: 1.7, tiles: Tiles::Slate(0x565b66) }, stacks: &[], faces: &[
        Face { wall: Render(0xe6e2d8), rows: &[row(4.6, &[1.25, 3.05], sash(0.95, 1.75, 2, 2))], dress: &[],
            shops: &[
                Shop { name: "SWEET PIC 'N' MIX", wide: 2.1, hand: Hand::Bold, sign: 0xf4d8e4, ink: 0xc2206a, frames: 0xe8e6e0, door: 0.24, way: 0.9, back: 0.25, trade: Trade::Cards, ..SHOP },
                Shop { name: "MOBILE PHONES", under: "STOURBRIDGE", wide: 2.2, hand: Hand::Bold, sign: 0x1c1c1c, door: 0.76, way: 0.9, back: 0.25, trade: Trade::Phones, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186275, floors: &[3.7, 7.0, 10.2], back: Render(0xd8d6ce), roof: Roof::Lead(0.4), stacks: &[(4.4, 5.0, 1.8)], faces: &[
        Face { side: 1, wall: Render(0xe9e9e4), rows: &[bays(4.1, &[2.6], Bay { wide: 3.1, tall: 2.6, storeys: &[(0.55, 2.3)], ..BAY }), row(7.6, &[1.75, 3.45], sash(1.0, 1.65, 1, 1).over(Head::Lintel(0xf0f0ea)))],
            dress: &[Dress::Piers { from: 7.2, to: 9.6, wide: 0.3, proud: 0.07, stone: Smooth(0xf0f0ea), at: &[0.9, 2.6, 4.3] }, Dress::Cornice { up: 9.75, tall: 0.35, proud: 0.26, stone: 0xf0f0ea, teeth: 0.0 }, Dress::Gable { u: [0.2, 5.0], up: 10.2, rise: 0.95, deep: 0.35, facing: Render(0xe9e9e4), tiles: Tiles::Slate(0x565b66), light: (0.0, 0.0) }],
            shops: &[Shop { name: "DIAMOND SCISSORS", hand: Hand::Bold, sign: 0x1b1b1b, door: 0.2, trade: Trade::Barber, ..SHOP }], ..BLANK },
        Face { side: 0, wall: Render(0xe2e1da), rows: &[row(4.6, &[2.5, 6.0], sash(0.95, 1.6, 2, 2)), row(7.8, &[2.5, 6.0], sash(0.95, 1.3, 2, 2))], dress: &[], ..BLANK },
    ] },
    House { id: 200186323, floors: &[4.1, 9.7], back: Brick(0x8a4636), roof: Roof::Mansard { steep: 3.3, back: 2.6, tiles: Tiles::Slate(0x565b66), sides: 1 }, stacks: &[], faces: &[
        Face { wall: Brick(0xa14a38), rows: &[row(4.35, &[1.0, 2.9, 4.8, 6.7, 8.6, 10.5, 12.4, 14.3, 16.2, 18.1, 20.0], lights(0.5, 3.7, 1, 0.3).framed(0x2b2d30))],
            dress: &[Dress::Panel { u: [0.0, 20.9], v: [8.2, 9.75], proud: 0.14, facing: Smooth(0xd9d6cc) }, Dress::Panel { u: [0.0, 20.9], v: [3.75, 4.2], proud: 0.1, facing: Smooth(0xd9d6cc) }],
            shops: &[
                Shop { name: "CARD STOP", wide: 6.3, hand: Hand::Bold, sign: 0xd61f6b, frames: 0xe4e6e8, door: 0.85, riser: (0.25, Smooth(0x55524c)), head: [2.9, 3.7], trade: Trade::Cards, ..SHOP },
                Shop { name: "CAFFE NERO", wide: 7.0, hand: Hand::Light, sign: 0x3f8fb8, frames: 0x1c1d1f, way: 1.6, back: 0.4, riser: (0.1, Smooth(0x2b2b2d)), head: [2.9, 3.7], trade: Trade::Cafe, hangs: true, ..SHOP },
                Shop { name: "Savers", wide: 7.6, hand: Hand::Bold, sign: 0x1f3f97, frames: 0xe4e6e8, door: 0.3, way: 1.7, back: 0.2, riser: (0.1, Smooth(0x55524c)), head: [2.9, 3.7], trade: Trade::Variety, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186320, floors: &[3.85, 7.0, 10.1], back: Brick(0x86443a), roof: GUTTERED, stacks: &[], faces: &[
        Face { wall: Brick(0x9c4a3a),
            rows: &[
                bays(4.05, &[2.6, 8.35, 14.1], Bay { plan: Plan::Square, wide: 2.1, deep: 0.45, tall: 5.7, storeys: &[(0.65, 2.15), (3.75, 5.25)], glazing: Glazing::Lights(2, 0.0), panels: Smooth(0x8d8a84), roof: (0x5c5c5c, 0.05), ..BAY }),
                row(4.75, &[5.5, 11.2], lights(1.7, 1.45, 2, 0.0)), row(7.85, &[5.5, 11.2], lights(1.7, 1.4, 2, 0.0)),
            ],
            dress: &[Dress::Band { up: 3.86, tall: 0.24, proud: 0.05, stone: 0xcbbd9b }, Dress::Band { up: 6.9, tall: 0.24, proud: 0.05, stone: 0xcbbd9b }, Dress::Band { up: 9.8, tall: 0.3, proud: 0.05, stone: 0xcbbd9b }, Dress::Piers { from: 4.1, to: 9.8, wide: 0.24, proud: 0.055, stone: Smooth(0xcbbd9b), at: &[0.15, 4.2, 6.8, 9.9, 12.5, 16.55] }],
            shops: &[
                Shop { name: "Boots", under: "OPTICIANS", wide: 5.6, hand: Hand::Script, sign: 0x14306e, frames: 0x14306e, door: 0.7, trade: Trade::Optician, hangs: true, ..SHOP },
                Shop { name: "HALAL MEAT", under: "STOURBRIDGE", wide: 5.0, hand: Hand::Bold, sign: 0x0f7d5c, ink: 0xf2d25a, frames: 0xd8dadc, door: 0.5, way: 2.4, back: 0.05, riser: (0.6, Smooth(0xe6e4de)), trade: Trade::Butcher, ..SHOP },
                Shop { sign: 0x2b2b2d, wide: 1.3, way: 0.9, back: 0.3, ..SHOP },
                Shop { name: "Bella Boo", wide: 4.8, hand: Hand::Script, sign: 0xf3d9e6, ink: 0xc43a86, frames: 0xe8e6e0, door: 0.8, trade: Trade::Clothes, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186264, floors: &[3.8, 6.9, 9.8], back: Render(0xd6d1c4), roof: Roof::Lead(0.6), stacks: &[(9.6, 5.0, 1.8)], faces: &[
        Face { wall: Render(0xece7da), rows: &[row(4.6, &[1.8], lights(1.7, 1.6, 3, 0.3).over(Head::Moulded(0xc89f86))), row(4.6, &[6.9], lights(2.3, 1.6, 3, 0.3).over(Head::Moulded(0xc89f86))), row(7.6, &[5.7, 8.2], sash(0.9, 1.3, 2, 2).over(Head::Moulded(0xc89f86)))],
            dress: &[Dress::Quoins { from: 3.9, to: 9.6, stone: 0xc89f86 }, Dress::Band { up: 7.25, tall: 0.12, proud: 0.05, stone: 0xc89f86 }, Dress::Striped { from: 3.9, to: 9.6, wide: 0.4, stone: 0xc89f86, at: &[3.6] }],
            shops: &[Shop { name: "daybreak FRESH FOODS", hand: Hand::Bold, sign: 0x1d9a4a, ink: 0xffffff, style: Style::Open, head: [2.9, 3.65], trade: Trade::Greengrocer, blind: Some((0x1d8a44, 0xf2efe4)), ..SHOP }], ..BLANK },
    ] },
    House { id: 150398071, floors: &[4.0, 8.4], back: Brick(0x6f4236), roof: Roof::Lead(0.6), stacks: &[], faces: &[
        Face { wall: Brick(0x7a4336), rows: &[row(4.9, &[7.2, 10.6, 14.0, 17.4], lights(1.15, 2.1, 1, 0.5))],
            dress: &[Dress::Panel { u: [0.0, 20.0], v: [7.85, 8.45], proud: 0.1, facing: Smooth(0xdedcd3) }, Dress::Piers { from: 4.0, to: 7.85, wide: 0.42, proud: 0.05, stone: Smooth(0xdedcd3), at: &[6.4, 8.0, 9.8, 11.4, 13.2, 14.8, 16.6, 18.2] }],
            shops: &[
                Shop { name: "HSBC", wide: 5.6, hand: Hand::Serif, sign: 0xf1f1ef, ink: 0x111111, frames: 0xe6e6e4, door: 0.35, way: 1.6, back: 0.2, riser: (0.1, Smooth(0x1a1a1c)), head: [2.95, 3.9], trade: Trade::Bank, hangs: true, ..SHOP },
                Shop { name: "HSBC", wide: 7.2, hand: Hand::Serif, sign: 0xf1f1ef, ink: 0x111111, frames: 0xe6e6e4, way: 0.0, back: 0.0, riser: (0.7, Smooth(0x1a1a1c)), head: [2.95, 3.9], trade: Trade::Office, ..SHOP },
                Shop { name: "HSBC", wide: 7.2, hand: Hand::Serif, sign: 0xf1f1ef, ink: 0x111111, frames: 0xe6e6e4, way: 0.0, back: 0.0, riser: (0.7, Smooth(0x1a1a1c)), head: [2.95, 3.9], trade: Trade::Office, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 150398053, floors: &[4.55, 4.7], back: Brick(0x6f4a3a), roof: Roof::Lead(0.4), stacks: &[(4.0, 9.0, 2.2)], faces: &[
        Face { side: 1, wall: Brick(0x5c8a3f), rows: &[], dress: &[],
            shops: &[Shop { name: "SOFFIO LOUNGE", under: "CAFE BAR", hand: Hand::Bold, sign: 0x5c8a3f, ink: 0x5a2a22, frames: 0x2b2320, door: 0.86, way: 1.3, back: 0.8, riser: (0.5, Brick(0x5c8a3f)), head: [2.9, 3.9], trade: Trade::Bar, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186246, floors: &[3.6, 6.6], back: Render(0xd6d6d4), roof: Roof::Gables { ends: &[[0.2, 4.5], [4.7, 9.0]], up: 3.6, deep: 7.4, tiles: Tiles::Clay(0x5f4234) }, stacks: &[(8.6, 5.5, 4.2)], faces: &[
        Face { wall: Render(0xe9e9ea), rows: &[bays(3.95, &[2.35, 6.85], Bay { wide: 2.0, deep: 0.6, tall: 2.1, storeys: &[(0.5, 1.85)], glazing: Glazing::Small(1, 2, 3), roof: (0x5f4234, 0.35), ..BAY })],
            dress: &[
                Dress::Timbers { u: [0.0, 9.2], v: [3.62, 6.6], every: 0.72, color: 0x55585e }, Dress::Panel { u: [1.75, 2.95], v: [7.1, 8.2], proud: 0.03, facing: Smooth(0x2b2e33) }, Dress::Panel { u: [6.25, 7.45], v: [7.1, 8.2], proud: 0.03, facing: Smooth(0x2b2e33) },
                Dress::Words { text: "COCK N", u: 3.95, up: 5.7, tall: 0.34, hand: Hand::Slab, ink: 0x26282c }, Dress::Words { text: "BULL", u: 4.05, up: 5.2, tall: 0.34, hand: Hand::Slab, ink: 0x26282c }, Dress::Words { text: ".CO", u: 4.2, up: 4.7, tall: 0.34, hand: Hand::Slab, ink: 0x26282c },
            ],
            shops: &[Shop { sign: 0xd4d4d2, frames: 0x8a8d90, way: 1.3, back: 0.4, riser: (0.6, Smooth(0x1a1a1c)), head: [2.75, 3.5], trade: Trade::Bar, ..SHOP }], ..BLANK },
        Face { side: 1, wall: Render(0xe6e6e4), rows: &[], dress: &[Dress::Timbers { u: [0.0, 7.4], v: [3.62, 6.6], every: 0.9, color: 0x55585e }], ..BLANK },
    ] },
    House { id: 200186252, floors: &[3.7, 7.2, 10.4], back: Brick(0x6f3426), roof: Roof::Ridge { deep: 7.0, up: 2.0, tiles: Tiles::Clay(0x5f4234) }, stacks: &[], faces: &[
        Face { wall: Brick(0x7a3527), rows: &[row(4.6, &[2.6], lights(1.5, 2.0, 2, 0.3).over(Head::Bricks(0x9a4a34))), row(7.9, &[2.6], lights(1.4, 1.7, 2, 0.3).over(Head::Bricks(0x9a4a34)))],
            dress: &[Dress::Band { up: 7.3, tall: 0.15, proud: 0.04, stone: 0x9a4a34 }, Dress::Gable { u: [1.3, 3.9], up: 10.4, rise: 1.7, deep: 2.6, facing: Render(0xe6e4dc), tiles: Tiles::Clay(0x5f4234), light: (0.8, 0.7) }],
            shops: &[Shop { sign: 0xf0f0ee, frames: 0x1c1c1e, door: 0.82, riser: (0.6, Smooth(0xe8e8e6)), trade: Trade::Bar, hangs: true, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186319, floors: &[3.7, 6.8, 9.8], back: Brick(0x96583a), roof: Roof::Gables { ends: &[[0.0, 5.7], [5.8, 11.5]], up: 3.3, deep: 12.0, tiles: Tiles::Clay(0x64493c) }, stacks: &[], faces: &[
        Face { wall: Brick(0xb06a44), rows: &[row(4.5, &[1.25, 2.85, 4.45, 7.05, 8.65, 10.25], lights(0.8, 1.55, 1, 0.3).silled(0xd8cdb4)), row(7.55, &[1.25, 2.85, 4.45, 7.05, 8.65, 10.25], lights(0.8, 1.4, 1, 0.3).silled(0xd8cdb4))], dress: &[],
            shops: &[
                Shop { name: "ECHOS", wide: 3.6, hand: Hand::Light, sign: 0x3a3a3e, door: 0.78, trade: Trade::Clothes, ..SHOP },
                Shop { name: "Mr Souvlaki", under: "GREEK STREET FOOD", wide: 3.9, hand: Hand::Bold, sign: 0x1f5a9a, frames: 0xe4e6e8, door: 0.5, trade: Trade::Takeaway, ..SHOP },
                Shop { name: "Gusto Di Italia", wide: 4.0, hand: Hand::Script, sign: 0x2f4a34, ink: 0xf4ecd8, door: 0.22, trade: Trade::Restaurant, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 200186277, floors: &[3.6, 6.8], back: Render(0xd6d3c8), roof: Roof::Ridge { deep: 6.5, up: 1.5, tiles: Tiles::Slate(0x565b66) }, stacks: &[(0.6, 3.2, 2.2), (5.5, 3.2, 2.2)], faces: &[
        Face { wall: Render(0xe8e6df), rows: &[row(4.3, &[1.35, 4.75], lights(1.35, 1.75, 2, 0.0).over(Head::Round(0xf0eee8))), row(4.3, &[3.05], lights(0.6, 1.6, 1, 0.0).over(Head::Round(0xf0eee8)))],
            dress: &[Dress::Cornice { up: 6.45, tall: 0.25, proud: 0.3, stone: 0xf0eee8, teeth: 0.9 }],
            shops: &[Shop { name: "Cake Box", hand: Hand::Bold, sign: 0xffffff, ink: 0xe5007d, frames: 0x1d4f9a, style: Style::Timber, door: 0.2, riser: (0.4, Smooth(0x1d4f9a)), trade: Trade::Bakery, ..SHOP }], ..BLANK },
    ] },
    House { id: 200186279, floors: &[3.9, 7.6], back: Brick(0x7d4a3a), roof: GUTTERED, stacks: &[], faces: &[
        Face { side: 1, wall: Brick(0x875040), rows: &[row(6.45, &[2.95, 8.45], lights(5.0, 0.7, 7, 0.0).silled(0xe4e2da))], dress: &[Dress::Panel { u: [0.0, 11.4], v: [7.2, 7.65], proud: 0.08, facing: Smooth(0xe4e2da) }],
            shops: &[
                Shop { name: "Nationwide", wide: 5.7, hand: Hand::Bold, sign: 0x1b2a7a, frames: 0xe4e6e8, door: 0.8, riser: (0.5, Smooth(0xd8d8d4)), trade: Trade::Bank, hangs: true, ..SHOP },
                Shop { name: "FLAME & ICE", under: "GREEK TWIST", wide: 5.7, hand: Hand::Bold, sign: 0x17777a, way: 1.6, back: 0.4, trade: Trade::Restaurant, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 150398084, floors: &[3.75, 7.1, 10.0], back: Brick(0x5a3a34), roof: Roof::Hipped { deep: 11.0, up: 2.2, tiles: Tiles::Clay(0x5f4438) }, stacks: &[(5.2, 5.0, 3.0)], faces: &[
        Face { wall: Brick(0x5a3a34), rows: &[row(4.5, &[1.6, 4.2], sash(1.0, 1.75, 3, 2).over(Head::Keyed(0xe6e0d0))), row(7.75, &[1.6, 4.2], sash(0.95, 1.35, 3, 2).over(Head::Keyed(0xe6e0d0)))],
            dress: &[Dress::Quoins { from: 3.9, to: 9.6, stone: 0xa4502f }, Dress::Cornice { up: 9.6, tall: 0.3, proud: 0.28, stone: 0xe0dac8, teeth: 0.0 }],
            shops: &[Shop { name: "MD SKIN", hand: Hand::Light, sign: 0x1d3557, frames: 0x8a8d90, door: 0.82, riser: (0.4, Smooth(0x9a9a98)), trade: Trade::Nails, ..SHOP }], ..BLANK },
        Face { side: 1, wall: Brick(0x5a3a34), rows: &[row(4.5, &[1.8, 5.4, 9.0], sash(1.0, 1.75, 3, 2).over(Head::Keyed(0xe6e0d0))), row(7.75, &[1.8, 5.4, 9.0], sash(0.95, 1.35, 3, 2).over(Head::Keyed(0xe6e0d0)))],
            dress: &[Dress::Cornice { up: 9.6, tall: 0.3, proud: 0.28, stone: 0xe0dac8, teeth: 0.0 }], ..BLANK },
    ] },
    House { id: 150398105, floors: &[3.85, 8.6], back: Render(0xc9c4b6), roof: Roof::Lead(1.2), stacks: &[], faces: &[
        Face { wall: Render(0xddd8cc), rows: &[row(4.75, &[1.45, 3.95, 6.45, 8.95], sash(1.1, 1.95, 3, 2))],
            dress: &[Dress::Piers { from: 4.0, to: 7.2, wide: 0.4, proud: 0.08, stone: Smooth(0xe6e2d8), at: &[0.22, 2.7, 5.2, 7.7, 10.18] }, Dress::Cornice { up: 7.2, tall: 0.4, proud: 0.3, stone: 0xe6e2d8, teeth: 0.0 }],
            shops: &[Shop { name: "JOHN PARGETER", under: "complete house furnishings", hand: Hand::Sans, sign: 0x1d3557, frames: 0x2b2d30, door: 0.5, way: 1.4, back: 0.7, trade: Trade::Furniture, ..SHOP }], ..BLANK },
    ] },
    House { id: 150398090, floors: &[3.85, 8.9], back: Render(0xc4baa2), roof: Roof::Lead(1.0), stacks: &[(7.3, 5.0, 1.4)], faces: &[
        Face { wall: Render(0xddd2ba), rows: &[row(4.85, &[1.9, 5.4, 9.2, 12.8], sash(1.15, 1.95, 3, 2))], dress: &[Dress::Cornice { up: 7.4, tall: 0.5, proud: 0.36, stone: 0xe6dcc6, teeth: 0.0 }, Dress::Band { up: 4.05, tall: 0.2, proud: 0.07, stone: 0xe6dcc6 }],
            shops: &[
                Shop { name: "2 SWEET", wide: 7.3, hand: Hand::Bold, sign: 0x0f7a3f, frames: 0xe8e8e6, door: 0.14, way: 1.3, trade: Trade::Cafe, ..SHOP },
                Shop { name: "PIZZA ONE", wide: 7.5, hand: Hand::Slab, sign: 0x1b1b1b, frames: 0x1b1b1b, door: 0.14, way: 1.2, trade: Trade::Takeaway, ..SHOP },
            ], ..BLANK },
    ] },
    House { id: 150398088, floors: &[3.65, 6.9, 8.0], back: Brick(0x523a32), roof: Roof::Gables { ends: &[[0.0, 5.7]], up: 3.5, deep: 14.0, tiles: Tiles::Clay(0x5f4436) }, stacks: &[], faces: &[
        Face { wall: Brick(0x5b4036), rows: &[row(4.4, &[2.85], small(2.4, 1.45, 3, 2, 3).over(Head::Bricks(0x7a5040))), row(6.65, &[2.85], small(2.2, 1.25, 3, 2, 3).over(Head::Bricks(0x7a5040)))], dress: &[Dress::Panel { u: [1.6, 4.1], v: [6.0, 6.45], proud: 0.02, facing: Smooth(0xe6e4dc) }],
            shops: &[Shop { name: "MANCAVE", under: "BARBERS", hand: Hand::Tall, sign: 0xc9c9c9, ink: 0x222222, frames: 0xe8e8e6, trade: Trade::Barber, ..SHOP }], ..BLANK },
    ] },
    // the north side of Coventry Street, from Nickolls & Perks' gates on
    House { id: 900000001, floors: &[3.3, 6.2], back: Render(0xd8d0b8), roof: Roof::Ridge { deep: 9.0, up: 3.0, tiles: Tiles::Clay(0x7a4a3c) }, stacks: &[], faces: &[
        Face { wall: Render(0xe8dcb8), rows: &[row(3.95, &[1.6, 4.4], sash(1.1, 1.5, 3, 2))], dress: &[],
            shops: &[Shop { name: "The French Deli", hand: Hand::Script, sign: 0xa8262a, ink: 0xf4e8c8, frames: 0xa8262a, style: Style::Timber, door: 0.7, riser: (0.5, Smooth(0xa8262a)), head: [2.5, 3.2], trade: Trade::Bakery, blind: Some((0xe8d070, 0xe8d070)), ..SHOP }], ..BLANK },
    ] },
    House { id: 900000002, floors: &[3.3, 5.9], back: Brick(0x7a4636), roof: Roof::Ridge { deep: 9.0, up: 2.6, tiles: Tiles::Clay(0x5f4438) }, stacks: &[(1.4, 4.0, 4.2)], faces: &[
        Face { wall: Render(0xeceae2), rows: &[row(3.95, &[1.5, 4.0], sash(1.1, 1.3, 3, 2))], dress: &[],
            shops: &[Shop { name: "COFTON", under: "AT THE BRIDGE", hand: Hand::Serif, sign: 0x8a2420, frames: 0x8a2420, style: Style::Timber, door: 0.24, riser: (0.6, Smooth(0x8a2420)), head: [2.5, 3.2], trade: Trade::Restaurant, ..SHOP }], ..BLANK },
    ] },
    House { id: 900000003, floors: &[3.5, 6.6], back: Brick(0x8a4a38), roof: Roof::Gables { ends: &[[0.2, 5.3]], up: 3.2, deep: 9.0, tiles: Tiles::Clay(0x7a4a3c) }, stacks: &[(5.0, 4.0, 4.6)], faces: &[
        Face { wall: Brick(0xa04a34), rows: &[bays(3.85, &[2.75], Bay { wide: 2.4, tall: 2.3, storeys: &[(0.5, 2.0)], ..BAY })], dress: &[Dress::Panel { u: [2.1, 3.4], v: [6.9, 8.2], proud: 0.03, facing: Smooth(0x2b2e33) }, Dress::Band { up: 6.5, tall: 0.18, proud: 0.05, stone: 0xb8604a }],
            shops: &[Shop { name: "VILLAGE BEAD", hand: Hand::Serif, sign: 0x5f8f88, frames: 0x5f8f88, style: Style::Timber, riser: (0.6, Smooth(0x5f8f88)), head: [2.6, 3.3], trade: Trade::Cards, ..SHOP }], ..BLANK },
    ] },
    House { id: 900000004, floors: &[3.5, 6.6], back: Brick(0x8a4a38), roof: Roof::Ridge { deep: 9.0, up: 3.0, tiles: Tiles::Clay(0x7a4a3c) }, stacks: &[], faces: &[
        Face { wall: Brick(0xa04a34), rows: &[bays(3.85, &[2.75], Bay { wide: 2.4, tall: 2.3, storeys: &[(0.5, 2.0)], ..BAY })], dress: &[Dress::Gable { u: [1.3, 4.2], up: 6.6, rise: 2.0, deep: 3.0, facing: Brick(0xa04a34), tiles: Tiles::Clay(0x7a4a3c), light: (1.0, 0.9) }],
            shops: &[Shop { name: "MY COFFEE STATION", hand: Hand::Bold, sign: 0xe8e0c8, ink: 0x3a2a1c, frames: 0xe8e0c8, style: Style::Timber, riser: (0.6, Smooth(0xe8e0c8)), head: [2.6, 3.3], door: 0.75, trade: Trade::Cafe, ..SHOP }], ..BLANK },
    ] },
    House { id: 900000005, floors: &[3.4, 5.9], back: Render(0xe6e4dc), roof: Roof::Gables { ends: &[[0.1, 5.6]], up: 3.0, deep: 9.0, tiles: Tiles::Clay(0x5f4438) }, stacks: &[], faces: &[
        Face { wall: Render(0xeceae2), rows: &[row(3.95, &[2.85], small(1.9, 1.2, 3, 2, 3).framed(BLACK))], dress: &[Dress::Timbers { u: [0.0, 5.7], v: [3.42, 5.9], every: 0.7, color: 0x1c1b1c }],
            shops: &[Shop { name: "SALON", hand: Hand::Light, sign: 0x24424a, frames: 0x24424a, style: Style::Timber, riser: (0.6, Smooth(0x24424a)), head: [2.5, 3.2], door: 0.25, trade: Trade::Barber, ..SHOP }], ..BLANK },
    ] },
    House { id: 900000006, floors: &[3.7, 6.8, 9.4], back: Brick(0x8a4a38), roof: Roof::Ridge { deep: 9.0, up: 2.4, tiles: Tiles::Slate(0x565b66) }, stacks: &[(1.5, 4.0, 3.6)], faces: &[
        Face { wall: Brick(0x93452f), rows: &[row(4.5, &[1.1, 2.95, 4.8], sash(1.05, 1.7, 2, 2).over(Head::Bricks(0xb0603f))), row(7.45, &[1.1, 2.95, 4.8], sash(1.0, 1.3, 2, 2).over(Head::Bricks(0xb0603f)))], dress: &[],
            shops: &[Shop { name: "STOURBRIDGE FISH BAR", hand: Hand::Bold, sign: 0x1f4e9b, door: 0.3, trade: Trade::Takeaway, ..SHOP }], ..BLANK },
    ] },
];

/// A name, what's under it, its lettering, the sign's colour and the letters', and the trade.
pub type Sign = (&'static str, &'static str, Hand, u32, u32, Trade);

/// A building in one of the side streets that's known: which it is, what its front's faced with, whether it has pointed gables, and
/// its shops from the left.
pub struct Beside {
    pub id: u32,
    pub wall: Facing,
    pub gables: bool,
    pub shops: &'static [Sign],
}

/// Where OpenStreetMap has a shop by name, or a photograph shows it.
pub const BESIDE: &[Beside] = &[
    // down Lower High Street, the right side and then the left
    Beside { id: 200186285, wall: Render(0xe2d8bf), gables: false, shops: &[("PHOENIX GAMES", "", Hand::Bold, 0x2b2b30, 0xe8a030, Trade::Variety), ("The Sweet Jar", "", Hand::Script, 0xd98aa5, 0xffffff, Trade::Cards)] },
    Beside { id: 200186309, wall: Brick(0x7a5040), gables: false, shops: &[("Dave's Deli", "", Hand::Script, 0x2f5a3a, 0xf4ecd8, Trade::Takeaway), ("SPECTACLE WAREHOUSE", "", Hand::Bold, 0x1f3f6a, 0xffffff, Trade::Optician)] },
    Beside {
        id: 200186296,
        wall: Brick(0x8a4a38),
        gables: false,
        shops: &[("SCARAB CAFE", "", Hand::Sans, 0x3a2a1c, 0xe8c878, Trade::Cafe), ("SOWERBYS", "SHOES", Hand::Serif, 0x1a1a1c, 0xffffff, Trade::Clothes), ("CATS PROTECTION", "", Hand::Bold, 0x5a2a7a, 0xffffff, Trade::Charity)],
    },
    Beside { id: 200186313, wall: Render(0xe6dcc4), gables: false, shops: &[("No.1 PIZZA", "", Hand::Bold, 0x161618, 0xffffff, Trade::Takeaway)] },
    // Market Street: the butcher across from the old fire station, and the terracotta shops of the 1880s
    Beside { id: 278768598, wall: Render(0xeceae2), gables: false, shops: &[("Mike Graham", "BUTCHERS", Hand::Serif, 0xa01c20, 0xffffff, Trade::Butcher), ("CLASSIC NEWS", "& OFF LICENCE", Hand::Bold, 0x1f4e9b, 0xffffff, Trade::Food)] },
    Beside {
        id: 200186233,
        wall: Brick(0xa5482f),
        gables: true,
        shops: &[("Luciano's", "", Hand::Script, 0x2f4a34, 0xf4ecd8, Trade::Restaurant), ("KEY TO THE SOLE", "", Hand::Bold, 0xe8e4da, 0x2b2b2e, Trade::Clothes), ("Male Rooms", "", Hand::Light, 0x1c1c1e, 0xffffff, Trade::Barber)],
    },
    Beside { id: 200186310, wall: Brick(0xa5482f), gables: true, shops: &[("CAFE EXPRESS", "", Hand::Serif, 0x7a1f2a, 0xf4e8d0, Trade::Cafe), ("UPHOLSTERY", "", Hand::Serif, 0x3a4636, 0xf0e8d4, Trade::Furniture)] },
    Beside { id: 200186239, wall: Brick(0xa5482f), gables: true, shops: &[("Crown Butchers", "", Hand::Serif, 0x8a1f24, 0xffffff, Trade::Butcher)] },
    // Foster Street, the north side and then the south
    Beside {
        id: 150398027,
        wall: Brick(0x8a3f30),
        gables: true,
        shops: &[("THE RED HOUSE", "BOUTIQUE", Hand::Serif, 0x8a1a20, 0xf4ecd8, Trade::Clothes), ("DRY CLEANERS", "", Hand::Bold, 0x2f6a9a, 0xffffff, Trade::Office), ("TANNING", "& BEAUTY", Hand::Light, 0xc89aa8, 0xffffff, Trade::Nails)],
    },
    Beside { id: 150398113, wall: Brick(0x7a4a3a), gables: false, shops: &[("Andrew Grant", "ESTATE AGENTS", Hand::Serif, 0x1c2c4a, 0xffffff, Trade::Office)] },
    Beside { id: 200186329, wall: Render(0xeceae4), gables: false, shops: &[("SUBWAY", "", Hand::Slab, 0x0a5a34, 0xf2c21e, Trade::Takeaway), ("TO LET", "", Hand::Sans, 0xd8d4ca, 0x2b2b2e, Trade::Empty)] },
    Beside { id: 200186304, wall: Render(0xeceae4), gables: false, shops: &[("ROMINO'S", "PIZZA & KEBABS", Hand::Bold, 0xb01c22, 0xffffff, Trade::Takeaway), ("TATTOO STUDIO", "", Hand::Tall, 0x18181a, 0xe8e4da, Trade::Barber)] },
];

/// What goes up where nothing's known: the trade and no name, as nobody'd be right about whose it was.
pub const LESSER: &[Sign] = &[
    ("CARPETS", "& FLOORING", Hand::Bold, 0x7a1f2a, 0xf4e8d0, Trade::Furniture),
    ("NEWSAGENT", "", Hand::Bold, 0x1f4e9b, 0xffffff, Trade::Food),
    ("HAIR", "", Hand::Light, 0x2c2c30, 0xffffff, Trade::Barber),
    ("FISH BAR", "", Hand::Script, 0x1c6a8a, 0xffffff, Trade::Takeaway),
    ("ALTERATIONS", "", Hand::Serif, 0x4a3a5a, 0xf0ead8, Trade::Clothes),
    ("TO LET", "", Hand::Sans, 0xd8d4ca, 0x2b2b2e, Trade::Empty),
    ("PET SHOP", "", Hand::Bold, 0x2f6a3a, 0xffffff, Trade::Variety),
    ("SOLICITORS", "", Hand::Serif, 0x24303e, 0xe8dcb8, Trade::Office),
    ("CAKES", "", Hand::Script, 0xc8a0b0, 0x4a2a34, Trade::Bakery),
    ("LAUNDRETTE", "", Hand::Bold, 0xdfe4e6, 0x1f4e9b, Trade::Office),
    ("COMPUTER REPAIRS", "", Hand::Sans, 0x22242a, 0x8ad0e8, Trade::Phones),
];

/// What the walls of the rest are faced with, by turns.
pub const WALLS: [Facing; 7] = [Brick(0x8f4632), Brick(0x7a4636), Render(0xe4ddc8), Brick(0x9a4a34), Render(0xeceae2), Brick(0xa05a3c), Brick(0x6b4a3c)];
