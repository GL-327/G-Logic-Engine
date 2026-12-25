//! A kit of fronts: what an ordinary building looks like when all that's known of it is its outline, how tall it is and what it's for.
//! `sort_of` says which of a dozen sorts it is, and each sort has its own rhythm of windows and doors, its own bricks, sills, lintels,
//! eaves and roof, as such buildings do in the Black Country. Which it is, is a guess, and so are its colours: whoever knows better
//! says so in `KNOWN`, with as much or as little as they know. `TOWN.md` says how to use it.

use super::high_street::LESSER;
use super::outlines_data::Outline;
use super::shopfronts::{Shop, Style, SHOP};
use super::terrace::{self, front, within, Dress, Face, House, Roof, Row, Tiles, What, BLANK};
use super::town;
use super::uses_data::ABOUT;
use super::windows::{chance, Bay, Glazing, Head, Plan, Window};
use super::works::{Facing, Works};
use glengine::glam::{Vec2, Vec3};
use glengine::render::Material;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Houses,
    Flats,
    Shop,
    Pub,
    Offices,
    Church,
    Dealer,
    Care,
    Garage,
    /// Something that's one of a kind.
    Other,
    Unknown,
}

/// How a roof lies: its ridge along the front or across it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lie {
    Along,
    Across,
    Flat,
    Unsaid,
}

pub struct About {
    pub id: u32,
    pub use_of: Use,
    pub storeys: u8,
    pub roof: Lie,
    /// Whether its front's on the way round the town or out to Oldswinford, where it has real windows to look in at and break. The
    /// others have theirs drawn on the wall.
    pub seen: bool,
}

/// The sorts of building there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// A row of the 1870s to 1900s: a door and a window each, two windows over.
    Terrace,
    /// Bigger and later, with bays and dressed stone.
    Villa,
    /// A pair of the 1930s: bays under a hipped roof, brick below and render or tiles above.
    Semi,
    /// The 1950s to 70s: wide windows, plain walls and a low roof.
    PostWar,
    Flats,
    Offices,
    /// Shops with rooms over them.
    Shops,
    /// A big shop or works in cladding on a low brick wall.
    Shed,
    Showroom,
    Church,
    Garage,
}

/// What's known of one building that the kit would otherwise guess at. Anything that's `None` or empty it goes on guessing.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub id: u32,
    pub sort: Option<Sort>,
    /// The wall, and what the upper floors are if it's something else.
    pub wall: Option<Facing>,
    pub upper: Option<Facing>,
    pub roof: Option<Tiles>,
    /// Window frames and doors.
    pub joinery: Option<u32>,
    pub door: Option<u32>,
    /// Its shops, from the left end of its first side.
    pub shops: &'static [Shop],
    /// Anything there is on its first side besides.
    pub dress: &'static [Dress<'static>],
}

pub const NOTHING: Known = Known { id: 0, sort: None, wall: None, upper: None, roof: None, joinery: None, door: None, shops: &[], dress: &[] };

use Facing::{Brick, Pale, Panels, Render, Smooth, Stone};

/// Buildings round the ring road and up Hagley Road that somebody's photographed or written about, short of a table of their own (see
/// `landmarks`). Sources are in `TOWN.md`.
pub const KNOWN: &[Known] = &[
    // private houses on New Road's south side are red brick, and the white terrace opposite's stucco
    Known { id: 278768596, sort: Some(Sort::Villa), wall: Some(Render(0xe9e6dc)), roof: Some(Tiles::Slate(0x565b66)), joinery: Some(0xf0efea), ..NOTHING },
    Known { id: 321609195, sort: Some(Sort::Villa), wall: Some(Brick(0x8f4632)), roof: Some(Tiles::Clay(0x6a4636)), door: Some(0x23478a), ..NOTHING },
    Known { id: 278769538, sort: Some(Sort::Offices), wall: Some(Smooth(0x8d9094)), upper: Some(Render(0xeceae4)), ..NOTHING },
    Known { id: 153525480, sort: Some(Sort::Flats), wall: Some(Brick(0xa0563a)), upper: None, roof: Some(Tiles::Clay(0x6a4636)), joinery: Some(0xf0efea), ..NOTHING },
    Known { id: 279176685, sort: Some(Sort::Flats), wall: Some(Panels(0xc9c4b8)), ..NOTHING },
    Known { id: 279176687, sort: Some(Sort::Flats), wall: Some(Panels(0xc9c4b8)), ..NOTHING },
    Known { id: 375283368, sort: Some(Sort::Offices), wall: Some(Panels(0xdcd9d2)), upper: Some(Panels(0x7a4a3a)), ..NOTHING },
    // Hagley Road
    Known { id: 278769518, sort: Some(Sort::Shops), wall: Some(Brick(0x6f3428)), ..NOTHING },
    Known { id: 278769502, sort: Some(Sort::Shops), wall: Some(Render(0xe6dcbc)), ..NOTHING },
    Known { id: 278769495, sort: Some(Sort::Showroom), wall: Some(Panels(0xb01c30)), ..NOTHING },
    Known { id: 910000001, sort: Some(Sort::Showroom), wall: Some(Panels(0x1d2f55)), ..NOTHING },
    Known { id: 278772201, sort: Some(Sort::PostWar), wall: Some(Render(0xa9aaa8)), ..NOTHING },
    Known { id: 891449758, sort: Some(Sort::Flats), wall: Some(Brick(0x9a4a34)), roof: Some(Tiles::Slate(0x565b66)), joinery: Some(0xf4f4f0), ..NOTHING },
    // the retail park and the garage, which are as such places are built
    Known { id: 972800305, sort: Some(Sort::Shed), wall: Some(Panels(0x4a5058)), ..NOTHING },
    Known { id: 617648787, sort: Some(Sort::Shed), wall: Some(Panels(0x5a3a34)), ..NOTHING },
    Known { id: 617647807, sort: Some(Sort::Shed), wall: Some(Panels(0xd8d4cc)), ..NOTHING },
    Known { id: 615883407, sort: Some(Sort::Shed), wall: Some(Panels(0x3d4a3c)), ..NOTHING },
    Known { id: 91217370, sort: Some(Sort::Showroom), wall: Some(Panels(0x9a9da0)), ..NOTHING },
    Known { id: 91217371, sort: Some(Sort::Shed), wall: Some(Panels(0xc8ccce)), ..NOTHING },
    Known { id: 27853390, sort: Some(Sort::Shed), wall: Some(Panels(0x9aa2ac)), ..NOTHING },
];

pub fn about(id: u32) -> Option<&'static About> {
    ABOUT.binary_search_by_key(&id, |about| about.id).ok().map(|k| &ABOUT[k])
}

/// Everything the kit has settled on for one building.
struct Look {
    sort: Sort,
    storeys: usize,
    wall: Facing,
    upper: Option<Facing>,
    tiles: Tiles,
    joinery: u32,
    door: u32,
    head: Head,
    sill: u32,
    /// Where the kit's own choices for this one come from.
    seed: Vec3,
    lie: Lie,
    seen: bool,
    known: Known,
}

/// Picks one of a few for a building, always the same one.
fn one<T: Copy>(seed: Vec3, salt: f32, of: &[T]) -> T {
    of[(chance(seed, salt) * of.len() as f32) as usize % of.len()]
}

/// Which sort it is by what it's for, how big and how tall, and whether it's one of a row.
pub fn sort_of(outline: &Outline) -> Sort {
    if let Some(sort) = known_of(outline).sort {
        return sort;
    }
    let (use_of, storeys, flat) = about(outline.id).map_or((Use::Unknown, 0, false), |about| (about.use_of, about.storeys, about.roof == Lie::Flat));
    let area = outline.area();
    let (row, tall) = (outline.joined != 0, outline.eaves);
    let middle = outline.ring.iter().map(|&p| Vec2::from(p)).sum::<Vec2>() / outline.ring.len() as f32;
    // the town and the way out of it are Victorian, and what's behind is later the further off it is
    let old = middle.distance(Vec2::new(150.0, 70.0)) < 330.0 || (middle.x > 380.0 && middle.x < 720.0 && middle.y > 280.0 && middle.y < 1130.0 && (middle.x - 420.0 - 0.33 * (middle.y - 420.0)).abs() < 90.0);
    let pick = chance(seed_of(outline), 3.0);
    match use_of {
        Use::Garage => Sort::Garage,
        Use::Church => Sort::Church,
        Use::Dealer => Sort::Showroom,
        Use::Care | Use::Flats => Sort::Flats,
        Use::Pub => Sort::Villa,
        Use::Shop if area > 650.0 => Sort::Shed,
        Use::Shop => Sort::Shops,
        Use::Offices if flat || storeys > 2 || area > 400.0 => Sort::Offices,
        Use::Offices => Sort::Villa,
        _ if tall < 3.2 && area < 60.0 => Sort::Garage,
        Use::Houses if area > 420.0 && storeys > 2 => Sort::Flats,
        Use::Houses if row && old => Sort::Terrace,
        Use::Houses if old => if tall > 6.2 || pick < 0.4 { Sort::Villa } else { Sort::Terrace },
        Use::Houses if row || tall < 4.6 => Sort::PostWar,
        Use::Houses => if pick < 0.55 { Sort::Semi } else { Sort::PostWar },
        _ if area > 900.0 && storeys < 3 => Sort::Shed,
        _ if flat && storeys > 1 && area > 160.0 => Sort::Offices,
        _ if storeys > 3 => Sort::Flats,
        _ if old && row => Sort::Terrace,
        _ if old => if pick < 0.5 { Sort::Villa } else { Sort::Terrace },
        _ if area > 300.0 => Sort::Offices,
        _ => if pick < 0.5 { Sort::PostWar } else { Sort::Semi },
    }
}

fn seed_of(outline: &Outline) -> Vec3 {
    Vec3::new(outline.ring[0].0, 0.0, outline.ring[0].1)
}

fn known_of(outline: &Outline) -> Known {
    KNOWN.iter().chain(town::KNOWN).find(|known| known.id == outline.id).copied().unwrap_or(NOTHING)
}

fn look(outline: &Outline) -> Look {
    let known = known_of(outline);
    let sort = sort_of(outline);
    let seed = seed_of(outline);
    // a street was mostly built at once, of one brick with one sort of roof
    let street = Vec3::new((seed.x / 55.0).floor(), 1.0, (seed.z / 55.0).floor());
    let told = about(outline.id);
    let each = match sort {
        Sort::Shed | Sort::Showroom | Sort::Church => 5.0,
        Sort::Offices | Sort::Flats => 3.2,
        _ => 3.0,
    };
    let storeys = told.map_or(0, |about| about.storeys as usize).clamp(1, 14);
    // what the map says is only believed if there's room for it
    let storeys = if told.is_none() || (outline.eaves / storeys as f32) < 2.2 || outline.eaves / storeys as f32 > 5.0 { (outline.eaves / each).round().clamp(1.0, 14.0) as usize } else { storeys };
    let painted = chance(seed, 21.0);
    let (wall, upper) = match sort {
        Sort::Terrace if painted < 0.18 => (one(seed, 22.0, &[Render(0xe4ddc8), Render(0xeceae2), Render(0xd9cdb4), Render(0xc9d0cf)]), None),
        Sort::Terrace => (one(street, 1.0, &[Brick(0x8f4632), Brick(0x9a4a34), Brick(0x7a3d2e), Brick(0x8a4a38), Brick(0xa05a3c)]), None),
        Sort::Villa if painted < 0.2 => (one(seed, 23.0, &[Render(0xece8dc), Render(0xe6dcc0)]), None),
        Sort::Villa => (one(seed, 24.0, &[Brick(0x9a4a34), Brick(0x8f4632), Brick(0xa6553a), Pale(0xb79a6c)]), None),
        Sort::Semi => (one(street, 2.0, &[Brick(0x8a4636), Brick(0x7a4636), Brick(0x94523c)]), one(street, 3.0, &[Some(Render(0xe6e0d0)), Some(Render(0xdcd6c6)), None, Some(Render(0xeceae2))])),
        Sort::PostWar => (one(street, 4.0, &[Brick(0x8a5f48), Brick(0x96684a), Pale(0xb08c62), Brick(0x7c4c3c), Brick(0x9c5a42)]), None),
        Sort::Flats => (one(seed, 25.0, &[Brick(0x7f5644), Brick(0x96684a), Pale(0xa9875e), Brick(0x8a4a3a)]), None),
        Sort::Offices => (one(seed, 26.0, &[Brick(0x7a4a3a), Brick(0x8a5b46), Pale(0xb59a72), Panels(0xb4b2aa), Brick(0x8f4632)]), None),
        Sort::Shops => (one(seed, 27.0, &[Brick(0x8f4632), Brick(0x7a4636), Render(0xe4ddc8), Brick(0x9a4a34), Render(0xeceae2), Brick(0x8a5b46)]), None),
        Sort::Shed => (one(seed, 28.0, &[Panels(0x8f9aa4), Panels(0xb9bcba), Panels(0x5f6c78), Panels(0x9a9584)]), None),
        Sort::Showroom => (Panels(0x8d9296), None),
        Sort::Church => (one(seed, 29.0, &[Brick(0x8f4632), Stone(0xb09a80), Brick(0x7a4636)]), None),
        Sort::Garage => (one(seed, 30.0, &[Brick(0x8a5f48), Render(0xd4cfc2), Brick(0x7a4636)]), None),
    };
    let tiles = match sort {
        Sort::Terrace | Sort::Villa | Sort::Church => one(street, 6.0, &[Tiles::Slate(0x565b66), Tiles::Slate(0x5f6470), Tiles::Clay(0x6a4636)]),
        Sort::Semi | Sort::Shops => one(street, 7.0, &[Tiles::Clay(0x7a4030), Tiles::Clay(0x6a4636), Tiles::Slate(0x5f6470)]),
        _ => one(street, 8.0, &[Tiles::Clay(0x5f4a40), Tiles::Clay(0x6b5446), Tiles::Slate(0x5a5c60)]),
    };
    let stone = one(street, 9.0, &[0xcfc8b6, 0xd8d0bc, 0xb9ab92]);
    let head = match sort {
        Sort::Terrace => one(street, 10.0, &[Head::Bricks(0x9a5a40), Head::Lintel(stone), Head::Splayed(stone), Head::Keyed(0xe4dfd0), Head::Bricks(0x5a4a4e)]),
        Sort::Villa => one(seed, 31.0, &[Head::Moulded(stone), Head::Splayed(stone), Head::Hood(stone), Head::Keyed(stone)]),
        Sort::Shops => one(seed, 32.0, &[Head::Bricks(0x9a5a40), Head::Splayed(0xd8d0bc), Head::Lintel(0xcfc8b6), Head::Moulded(0xe4dfd0)]),
        Sort::Semi => Head::Bricks(0x8a4a38),
        Sort::PostWar | Sort::Flats => Head::Plain,
        _ => Head::Plain,
    };
    Look {
        sort,
        storeys,
        wall: known.wall.unwrap_or(wall),
        upper: if known.wall.is_some() { known.upper } else { known.upper.or(upper) },
        tiles: known.roof.unwrap_or(tiles),
        joinery: known.joinery.unwrap_or(match sort {
            Sort::Offices | Sort::Showroom | Sort::Shed => one(seed, 33.0, &[0x2b2d30, 0x3a3f44, 0xd8dad8]),
            _ => one(seed, 34.0, &[0xf0efea, 0xf0efea, 0xe9e7df, 0xf0efea, 0x3a3d3a, 0x5a3f2c]),
        }),
        door: known.door.unwrap_or(one(seed, 35.0, &[0x1f3a2c, 0x7a1f22, 0x1d2b4a, 0x23262a, 0xe9e7df, 0x4a2f22, 0x2f6a72, 0x5a2a4a, 0x8a8d8a])),
        head,
        sill: match sort {
            Sort::PostWar | Sort::Flats | Sort::Semi => one(street, 11.0, &[0xb4aca0, 0x7a4a3a, 0xd8d6d0]),
            _ => stone,
        },
        seed,
        lie: told.map_or(Lie::Unsaid, |about| about.roof),
        seen: told.is_some_and(|about| about.seen),
        known,
    }
}

/// The wall and the roof as they're seen from far off.
pub fn colours(outline: &Outline) -> (Facing, Material) {
    let look = look(outline);
    let flat = outline.top - outline.eaves < 1.0 || matches!(look.sort, Sort::Shed | Sort::Showroom) || look.lie == Lie::Flat;
    (look.upper.unwrap_or(look.wall), if flat { Tiles::Slate(0x6a6d72) } else { look.tiles }.material())
}

/// One side of it as it's put together, before it's handed on: lists of its own of what a `Face` only points to.
struct Side {
    rows: Vec<(f32, Vec<f32>, What)>,
    dress: Vec<Dress<'static>>,
    shops: Vec<Shop>,
}

/// What a side is to a building.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    /// On the street, or the longest there is.
    Front,
    Back,
    /// A gable or a flank.
    End,
    /// Up against next door, or too short for anything.
    Blank,
}

const TWO_UP: &[(f32, f32)] = &[(0.65, 2.3), (3.45, 4.95)];
const ONE_UP: &[(f32, f32)] = &[(0.6, 2.35)];

/// Puts a building up as the kit has it.
pub fn raise(works: &mut Works, outline: &Outline) {
    let look = look(outline);
    let count = outline.ring.len();
    let eaves = outline.eaves.max(2.3);
    let storeys = look.storeys;
    // a taller ground floor where there are shops, and an even share for the rest
    let ground = match look.sort {
        Sort::Shops | Sort::Offices => (eaves / storeys as f32 + 0.4).max(3.4).min(eaves),
        _ => eaves / storeys as f32,
    };
    let floors: Vec<f32> = if storeys == 1 { vec![eaves - 0.1, eaves] } else { (0..storeys).map(|k| ground + (eaves - ground) * k as f32 / (storeys - 1) as f32).collect() };
    let sides: Vec<(f32, Vec3)> = (0..count).map(|side| { let (frame, long) = front(outline, side); (long, frame.along) }).collect();
    let joined = |side: usize| outline.joined >> side & 1 == 1;
    let open: Vec<usize> = (0..count).filter(|&side| !joined(side) && sides[side].0 >= 2.4).collect();
    let main = if outline.fronts > 0 { 0 } else { open.iter().copied().max_by(|&a, &b| sides[a].0.total_cmp(&sides[b].0)).unwrap_or(0) };
    let part = |side: usize| {
        if !open.contains(&side) {
            Part::Blank
        } else if side < outline.fronts || side == main {
            Part::Front
        } else if sides[side].1.dot(sides[main].1).abs() > 0.8 {
            Part::Back
        } else {
            Part::End
        }
    };
    let made: Vec<Side> = (0..count).map(|side| dressed(&look, part(side), side, (sides[side].0, outline.area() / sides[side].0.max(1.0)), &floors, eaves)).collect();
    let rows: Vec<Vec<Row>> = made.iter().map(|side| side.rows.iter().map(|(up, at, what)| Row { up: *up, at, what: *what }).collect()).collect();
    let mut faces: Vec<Face> = Vec::new();
    for side in (0..count).filter(|&side| part(side) != Part::Blank) {
        let shown = part(side) == Part::Front && look.seen;
        let whole = Face { side, wall: look.wall, rows: &rows[side], dress: &made[side].dress, shops: &made[side].shops, drawn: !shown, ..BLANK };
        match look.upper.filter(|_| storeys > 1 && made[side].shops.is_empty()) {
            // two storeys of different stuff are two walls, one on the other
            Some(upper) => {
                faces.push(Face { rise: [0.0, floors[0]], dress: &[], ..whole });
                faces.push(Face { rise: [floors[0], eaves], wall: upper, ..whole });
            }
            None => faces.push(whole),
        }
    }
    let rise = (outline.top - eaves).clamp(0.0, 5.0);
    let (frame, long) = front(outline, 0);
    let depth = outline.ring.iter().map(|&p| -within(frame, p)[1]).fold(0.0, f32::max);
    let ends = [[0.0, long]];
    let across = match look.lie {
        Lie::Across => true,
        Lie::Along => false,
        _ => depth > 1.6 * long && long < 9.0,
    };
    let steep = |over: f32| rise.min(0.62 * over).max(0.28 * over).min(4.6);
    let roof = if look.lie == Lie::Flat || rise < 0.9 || matches!(look.sort, Sort::Shed | Sort::Showroom) && rise < 2.0 || outline.area() > 1100.0 {
        Roof::Lead(if matches!(look.sort, Sort::Garage) { 0.1 } else { 0.35 })
    } else if across {
        Roof::Gables { ends: &ends, up: steep(long), deep: depth, tiles: look.tiles }
    } else {
        let deep = depth.min(if depth < 13.0 { 13.0 } else { 10.5 });
        let up = steep(deep);
        if look.sort == Sort::Semi && long > 0.9 * deep { Roof::Hipped { deep, up, tiles: look.tiles } } else { Roof::Ridge { deep, up, tiles: look.tiles } }
    };
    // stacks on the walls between one house and the next
    let mut stacks: Vec<(f32, f32, f32)> = Vec::new();
    if !matches!(roof, Roof::Lead(_)) && matches!(look.sort, Sort::Terrace | Sort::Villa | Sort::Semi | Sort::Shops) {
        let deep = depth.min(10.5);
        let up = match roof {
            Roof::Ridge { up, .. } | Roof::Hipped { up, .. } | Roof::Gables { up, .. } => up,
            _ => 0.0,
        };
        let homes = units(long, unit(look.sort)).0;
        if across {
            stacks.push((0.5 * long, 0.3 * depth, up + 0.9));
        } else {
            stacks.extend((0..=homes / 2).map(|k| ((long * (2 * k) as f32 / homes as f32).clamp(0.55, long - 0.55), 0.5 * deep, up + 0.9)));
        }
    }
    let back = match look.wall {
        Brick(_) | Pale(_) | Panels(_) => look.wall,
        _ if look.sort == Sort::Terrace || look.sort == Sort::Shops => Brick(0x7a4636),
        _ => look.wall,
    };
    terrace::raise(works, outline, &House { id: outline.id, floors: &floors, faces: &faces, back, roof, stacks: &stacks });
}

/// How far along a house's front each of its doors is.
pub fn doors(outline: &Outline) -> Vec<f32> {
    let share = match sort_of(outline) {
        Sort::Terrace | Sort::Semi => 0.2,
        Sort::Villa => 0.22,
        Sort::PostWar => 0.17,
        _ => return Vec::new(),
    };
    let (count, wide) = units(front(outline, 0).1, unit(sort_of(outline)));
    (0..count).map(|k| wide * (k as f32 + if k % 2 == 0 { share } else { 1.0 - share })).collect()
}

/// How wide one of a sort's repeats is: a house, or a window's share of a wall.
fn unit(sort: Sort) -> f32 {
    match sort {
        Sort::Terrace => 4.9,
        Sort::Villa => 7.4,
        Sort::Semi => 6.6,
        Sort::PostWar => 6.2,
        Sort::Flats => 3.5,
        Sort::Offices => 3.1,
        Sort::Shops => 6.0,
        Sort::Shed => 6.0,
        Sort::Showroom => 5.0,
        Sort::Church => 3.6,
        Sort::Garage => 2.7,
    }
}

/// How many of those there are along a wall, and how wide that makes each.
fn units(long: f32, unit: f32) -> (usize, f32) {
    let count = (long / unit).round().max(1.0);
    (count as usize, long / count)
}

/// What there is on a side that's so long, with so much of the building behind it.
fn dressed(look: &Look, part: Part, side: usize, (long, deep): (f32, f32), floors: &[f32], eaves: f32) -> Side {
    let mut on = Side { rows: Vec::new(), dress: Vec::new(), shops: Vec::new() };
    if part == Part::Blank {
        return on;
    }
    let (count, wide) = units(long, unit(look.sort));
    let start = |k: usize| wide * k as f32;
    let foot = |storey: usize| if storey == 0 { 0.0 } else { floors[storey - 1] };
    let head_of = |storey: usize| if storey < floors.len() && floors.len() == look.storeys && look.storeys > 1 { floors[storey] } else { eaves };
    let sash = |wide: f32, tall: f32| Window { size: (wide, tall), glazing: Glazing::Sash(one(look.seed, 40.0, &[1, 2, 2]), 1), joinery: look.joinery, head: look.head, sill: Some(look.sill) };
    let lights = |wide: f32, tall: f32, lights: usize, top: f32| Window { size: (wide, tall), glazing: Glazing::Lights(lights, top), joinery: look.joinery, head: look.head, sill: Some(look.sill) };
    // so tall that there's a lintel's room over it, whatever the storey is
    let fit = |storey: usize, sill: f32, tall: f32| tall.min(head_of(storey) - foot(storey) - sill - 0.32).max(0.5);
    // whatever would go off the end of the wall or into something that's there already is left out
    let put = |rows: &mut Vec<(f32, Vec<f32>, What)>, up: f32, at: Vec<f32>, what: What| {
        let size = |what: &What| match what {
            What::Window(window) => window.size,
            What::Bay(bay) => (bay.wide, bay.tall),
            What::Door { size, .. } | What::Way { size, .. } => *size,
        };
        let (wide, tall) = size(&what);
        let half = 0.5 * wide + 0.12;
        let meets = |at: f32| {
            rows.iter().any(|(other, places, what)| {
                let (across, high) = size(what);
                up < other + high + 0.1 && other < &(up + tall + 0.1) && places.iter().any(|place| (place - at).abs() < half + 0.5 * across)
            })
        };
        let at: Vec<f32> = at.into_iter().filter(|&at| at - half > 0.0 && at + half < long && !meets(at)).collect();
        if !at.is_empty() {
            rows.push((up, at, what));
        }
    };
    let rows = &mut on.rows;
    let every = |share: f32| (0..count).map(|k| start(k) + share * wide).collect::<Vec<f32>>();
    // next-door neighbours' doors are side by side, and their windows
    let handed = |share: f32| (0..count).map(|k| start(k) + if k % 2 == 0 { share } else { 1.0 - share } * wide).collect::<Vec<f32>>();
    let door = |size: (f32, f32), head: Head| What::Door { size, color: look.door, head };
    match (look.sort, part) {
        (Sort::Garage, Part::Front) => {
            let paint = one(look.seed, 41.0, &[0xe8e6df, 0x4a5a48, 0x2d4468, 0xd8d6d0, 0x7a2a22]);
            for k in 0..count {
                on.dress.push(Dress::Panel { u: [start(k) + 0.2, start(k) + wide - 0.2], v: [0.03, (eaves - 0.35).min(2.15)], proud: 0.03, facing: Panels(paint) });
            }
        }
        (Sort::Garage, _) => {}
        (Sort::Terrace, Part::Front) => {
            let bays = chance(look.seed, 42.0) < 0.3 && look.known.shops.is_empty() && look.seen;
            put(rows, 0.0, handed(0.2), door((0.95, fit(0, 0.05, 2.5)), look.head));
            if bays {
                let bay = Bay { plan: one(look.seed, 43.0, &[Plan::Canted, Plan::Square]), wide: 1.9, deep: 0.55, tall: 2.6, storeys: ONE_UP, glazing: Glazing::Sash(1, 1), joinery: look.joinery, panels: look.wall, roof: (0x5a5c60, 0.5) };
                put(rows, 0.0, handed(0.64), What::Bay(bay));
            } else {
                put(rows, 0.8, handed(0.64), What::Window(sash(1.25, fit(0, 0.8, 1.65))));
            }
            for storey in 1..look.storeys {
                let window = What::Window(sash(0.95, fit(storey, 0.75, if storey + 1 == look.storeys && storey > 1 { 1.2 } else { 1.6 })));
                put(rows, foot(storey) + 0.75, every(0.26), window);
                put(rows, foot(storey) + 0.75, every(0.74), window);
            }
        }
        (Sort::Villa, Part::Front) => {
            let stone = look.sill;
            let bay = Bay { plan: Plan::Canted, wide: 2.6, deep: 0.75, tall: if look.storeys > 1 { 5.35 } else { 2.7 }, storeys: if look.storeys > 1 { TWO_UP } else { ONE_UP }, glazing: Glazing::Sash(1, 1), joinery: look.joinery, panels: Smooth(stone), roof: (0x5a5c60, 0.55) };
            let bays = look.seen && wide > 6.0 && eaves > 5.7 || look.storeys == 1 && look.seen;
            put(rows, 0.0, handed(0.22), door((1.15, fit(0, 0.05, 2.7)), Head::Moulded(stone)));
            if bays {
                put(rows, 0.0, handed(0.68), What::Bay(bay));
            } else {
                put(rows, 0.7, handed(0.68), What::Window(sash(1.5, fit(0, 0.7, 1.9))));
            }
            for storey in 1..look.storeys {
                let window = What::Window(sash(1.0, fit(storey, 0.7, 1.75)));
                put(rows, foot(storey) + 0.7, handed(0.22), window);
                if !(bays && storey == 1) {
                    put(rows, foot(storey) + 0.7, handed(0.56), window);
                    put(rows, foot(storey) + 0.7, handed(0.8), window);
                }
            }
            on.dress.push(Dress::Quoins { from: 0.0, to: eaves - 0.3, stone });
            if look.storeys > 1 {
                on.dress.push(Dress::Band { up: floors[0] - 0.1, tall: 0.18, proud: 0.05, stone });
            }
        }
        (Sort::Semi, Part::Front) => {
            put(rows, 0.0, handed(0.2), door((1.05, fit(0, 0.05, 2.25)), Head::Plain));
            for storey in 0..look.storeys {
                put(rows, foot(storey) + 0.85, handed(0.66), What::Window(lights(2.3, fit(storey, 0.85, 1.35), 4, 0.28)));
                if storey > 0 {
                    put(rows, foot(storey) + 0.95, handed(0.2), What::Window(lights(0.8, fit(storey, 0.95, 1.05), 1, 0.3)));
                }
            }
        }
        (Sort::PostWar, Part::Front) => {
            put(rows, 0.0, handed(0.17), door((0.95, 2.1), Head::Plain));
            put(rows, 0.75, handed(0.62), What::Window(lights(2.35, fit(0, 0.75, 1.4), 3, 0.0)));
            for storey in 1..look.storeys {
                put(rows, foot(storey) + 0.95, handed(0.68), What::Window(lights(1.9, fit(storey, 0.95, 1.2), 2, 0.0)));
                put(rows, foot(storey) + 0.95, handed(0.22), What::Window(lights(1.1, fit(storey, 0.95, 1.2), 2, 0.0)));
            }
            if look.storeys > 1 && chance(look.seed, 44.0) < 0.5 {
                // boards or tiles between the windows, as they did
                let facing = one(look.seed, 45.0, &[Smooth(0xe6e4dc), Panels(0x7a4a3a), Panels(0x9aa39c)]);
                for middle in handed(0.64) {
                    let half = (0.33 * wide).min(1.35);
                    if middle - half > 0.05 && middle + half < long - 0.05 && floors[0] + 0.9 - (0.75 + fit(0, 0.75, 1.4) + 0.05) > 0.3 {
                        on.dress.push(Dress::Panel { u: [middle - half, middle + half], v: [0.75 + fit(0, 0.75, 1.4) + 0.05, floors[0] + 0.86], proud: 0.03, facing });
                    }
                }
            }
        }
        // the backs of houses: whatever was needed, none of it lined up for looks
        (Sort::Terrace | Sort::Villa | Sort::Semi | Sort::PostWar | Sort::Shops, Part::Back) => {
            put(rows, 0.0, handed(0.24), What::Door { size: (0.9, 2.05), color: 0xe4e2da, head: Head::Plain });
            for storey in 0..look.storeys {
                put(rows, foot(storey) + 0.95, handed(0.66), What::Window(lights(if storey == 0 { 1.7 } else { 1.2 }, fit(storey, 0.95, 1.15), 2, 0.3)));
                if storey > 0 {
                    put(rows, foot(storey) + 1.15, handed(0.24), What::Window(lights(0.65, fit(storey, 1.15, 0.9), 1, 0.35)));
                }
            }
        }
        (Sort::Terrace | Sort::Villa | Sort::Semi | Sort::PostWar | Sort::Shops, Part::End) => {
            let lot = |salt: f32| chance(look.seed, salt + 9.0 * side as f32);
            // the landing's window and the bathroom's, a storey over one another more or less
            let at = long * (0.3 + 0.35 * lot(47.0));
            for storey in 0..look.storeys {
                if storey > 0 && lot(48.0 + storey as f32) < 0.85 || storey == 0 && lot(56.0) < 0.45 {
                    put(rows, foot(storey) + 1.05, vec![at], What::Window(lights(if lot(57.0) < 0.5 { 0.65 } else { 0.95 }, fit(storey, 1.05, 1.1), 1, 0.35)));
                }
                // a long flank has rooms down it, each with its window
                if long > 9.5 {
                    let (count, wide) = units(long, 4.2);
                    let window = What::Window(lights(1.1, fit(storey, 0.95, 1.2), 2, 0.3));
                    put(rows, foot(storey) + 0.95, (0..count).filter(|&k| lot(80.0 + (k * 3 + storey) as f32) < 0.72).map(|k| wide * (k as f32 + 0.5)).collect(), window);
                } else if long > 7.5 && lot(58.0 + storey as f32) < 0.45 {
                    put(rows, foot(storey) + 0.95, vec![if at < 0.5 * long { 0.8 * long } else { 0.2 * long }], What::Window(lights(1.15, fit(storey, 0.95, 1.15), 2, 0.3)));
                }
            }
            if lot(61.0) < 0.5 {
                put(rows, 0.0, vec![if at < 0.5 * long { long - 1.1 } else { 1.1 }], What::Door { size: (0.85, 2.0), color: look.door, head: Head::Plain });
            }
            // a breast where the fires were, going up into the stack
            if matches!(look.sort, Sort::Terrace | Sort::Villa | Sort::Semi) && lot(62.0) < 0.55 && long > 5.0 {
                let middle = if at < 0.5 * long { 0.66 * long } else { 0.34 * long };
                if (middle - at).abs() > 1.3 {
                    on.dress.push(Dress::Panel { u: [middle - 0.62, middle + 0.62], v: [-0.3, eaves + 0.25], proud: 0.23, facing: look.upper.filter(|_| look.storeys == 1).unwrap_or(look.wall) });
                }
            }
            if lot(63.0) < 0.6 {
                let u = 0.18 * long + 0.5 * lot(64.0);
                on.dress.push(Dress::Flue { u, up: foot(look.storeys - 1) + 1.9 });
            }
            let iron = one(look.seed, 55.0, &[0x1d1e20, 0xe9e7df, 0x1d1e20, 0x4a4a4c]);
            on.dress.push(Dress::Pipe { at: if lot(65.0) < 0.5 { 0.22 } else { long - 0.22 }, from: 0.0, to: eaves, color: iron });
            if lot(66.0) < 0.16 && long > 5.0 {
                // where there was a painted sign once, or somebody's writing was
                let (u, v) = (0.16 * long, 0.42 * eaves);
                on.dress.push(Dress::Panel { u: [u, u + 0.45 * long], v: [v, (v + 1.7).min(eaves - 0.3)], proud: 0.004, facing: one(look.seed, 67.0, &[Render(0xcfc9ba), Render(0xb9b2a2), Render(0xa8a49a)]) });
            }
            if lot(68.0) < 0.14 {
                on.dress.push(Dress::Ivy { u: if lot(69.0) < 0.5 { [0.0, 0.42 * long] } else { [0.55 * long, long] }, up: eaves * (0.5 + 0.45 * lot(70.0)) });
            }
        }
        (Sort::Shops, Part::Front) => {
            let known = look.known.shops;
            let shops = if known.is_empty() { (long / 6.5).round().max(1.0) as usize } else { known.len() };
            let turn = (chance(look.seed, 49.0) * LESSER.len() as f32) as usize;
            // no shop's shallower than the walk in through its door and a bit, and one round a corner from another has windows on it
            let room = long > 4.2 && deep > 6.5 && side == 0;
            if !room {
                put(rows, 0.75, every(0.5), What::Window(lights((0.6 * wide).min(2.6), fit(0, 0.75, 1.9), 2, 0.2)));
            }
            for k in 0..if room { shops } else { 0 } {
                on.shops.push(match known.get(k) {
                    Some(shop) => *shop,
                    None => {
                        let (name, under, hand, sign, ink, trade) = LESSER[(turn + 5 * side + k) % LESSER.len()];
                        let style = if chance(look.seed, 50.0 + k as f32) < 0.3 { Style::Timber } else { Style::Glass };
                        let frames = if style == Style::Timber { sign } else { 0x2b2d30 };
                        Shop { name, under, hand, sign, ink, trade, style, frames, deep: 6.0, door: if k % 2 == 0 { 0.2 } else { 0.8 }, head: [floors[0] - 1.0, floors[0] - 0.25], riser: (0.5, Smooth(frames)), ..SHOP }
                    }
                });
            }
            for storey in 1..look.storeys {
                let tall = fit(storey, 0.8, 1.65);
                let window = What::Window(sash(1.05, tall));
                let (count, wide) = units(long, 2.7);
                put(rows, foot(storey) + 0.8, (0..count).map(|k| wide * (k as f32 + 0.5)).collect(), window);
            }
            on.dress.push(Dress::Band { up: eaves - 0.35, tall: 0.2, proud: 0.07, stone: 0xbfb7a4 });
        }
        (Sort::Flats, Part::End) if long < 14.0 => {
            for storey in 0..look.storeys {
                put(rows, foot(storey) + 1.0, vec![0.5 * long], What::Window(lights(0.9, fit(storey, 1.0, 1.1), 1, 0.3)));
            }
        }
        (Sort::Flats, _) => {
            for storey in 0..look.storeys {
                let mut at = every(0.5);
                if storey == 0 && part == Part::Front {
                    // a way in to every few flats, with the stairs over it
                    let ways: Vec<f32> = at.iter().copied().skip(1).step_by(4).collect();
                    at.retain(|at| !ways.contains(at));
                    put(rows, 0.0, ways, What::Door { size: (1.5, 2.25), color: one(look.seed, 51.0, &[0x2d4468, 0x3a3d3a, 0x7a1f22]), head: Head::Plain });
                }
                put(rows, foot(storey) + 0.85, at, What::Window(lights(1.9, fit(storey, 0.85, 1.4), 2, 0.0)));
                if storey > 0 && look.storeys < 6 {
                    on.dress.push(Dress::Band { up: foot(storey) - 0.12, tall: 0.24, proud: 0.03, stone: 0xb9b4a8 });
                }
            }
        }
        (Sort::Offices, _) => {
            for storey in 0..look.storeys {
                let mut at = every(0.5);
                if storey == 0 && part == Part::Front {
                    let way = at[at.len() / 2];
                    at.retain(|at| *at != way);
                    put(rows, 0.0, vec![way], What::Door { size: (1.7, 2.4), color: 0x2b2d30, head: Head::Plain });
                }
                let sill = if storey == 0 { 0.7 } else { 0.85 };
                put(rows, foot(storey) + sill, at, What::Window(lights((0.84 * wide).min(2.6), fit(storey, sill, 1.7), 2, if look.storeys > 2 { 0.0 } else { 0.25 })));
                if storey > 0 {
                    on.dress.push(Dress::Band { up: foot(storey) - 0.15, tall: 0.3, proud: 0.03, stone: 0xb4afa4 });
                }
            }
        }
        (Sort::Church, _) => {
            let tall = (0.62 * eaves).clamp(1.6, 4.2);
            let mut at = every(0.5);
            if part == Part::Front {
                let way = at[0];
                at.retain(|at| *at != way);
                put(rows, 0.0, vec![way], What::Door { size: (1.6, 2.7), color: 0x4a2f22, head: Head::Round(look.sill) });
            }
            put(rows, 0.24 * eaves, at, What::Window(Window { size: (1.05, tall), glazing: Glazing::Small(1, 3, 7), joinery: 0x55524c, head: Head::Round(look.sill), sill: Some(look.sill) }));
            on.dress.push(Dress::Band { up: 0.2 * eaves - 0.35, tall: 0.16, proud: 0.06, stone: look.sill });
        }
        (Sort::Shed, _) => {
            // a low wall of brick under the cladding, and shutters at the back
            on.dress.push(Dress::Panel { u: [0.0, long], v: [-0.3, 1.0], proud: 0.05, facing: one(look.seed, 52.0, &[Brick(0x7a4636), Brick(0x8a5f48), Brick(0x5a4a4e)]) });
            if part == Part::Front {
                let middle = long * (0.3 + 0.4 * chance(look.seed, 53.0));
                let half = (0.2 * long).clamp(1.6, 5.0);
                put(rows, 1.05, vec![middle - half - 2.0, middle + half + 2.0], What::Window(lights(2.6, 1.5, 2, 0.0)));
                put(rows, 0.0, vec![middle], What::Door { size: (2.0, 2.4), color: 0x2b2d30, head: Head::Plain });
                on.dress.push(Dress::Panel { u: [(middle - half).max(0.2), (middle + half).min(long - 0.2)], v: [(eaves - 1.5).max(2.7), (eaves - 0.35).max(3.2)], proud: 0.12, facing: Smooth(one(look.seed, 54.0, &[0x1f4e9b, 0xb0242a, 0x2f6a3c, 0x2b2d30])) });
            } else if long > 7.0 && part == Part::Back {
                for k in (0..count).step_by(3) {
                    on.dress.push(Dress::Panel { u: [start(k) + 1.0, (start(k) + 4.4).min(long - 0.2)], v: [0.02, (eaves - 0.6).min(3.8)], proud: 0.07, facing: Panels(0x9da3a6) });
                }
            }
            on.dress.push(Dress::Band { up: eaves - 0.28, tall: 0.28, proud: 0.05, stone: 0x5f6468 });
            // it isn't all one sheet: pipes from the gutter, a way out, louvres and a window to an office
            on.dress.extend((0..=count).step_by(2).map(|k| Dress::Pipe { at: start(k).clamp(0.12, long - 0.12), from: 0.0, to: eaves - 0.2, color: 0x4a4e52 }));
            if part != Part::Front && long > 5.0 {
                put(rows, 0.0, vec![start(count - 1) + 0.75 * wide], What::Door { size: (1.0, 2.1), color: 0x3a5a48, head: Head::Plain });
                put(rows, 1.15, vec![0.35 * wide, 0.35 * wide + 2.0], What::Window(lights(1.5, 1.0, 2, 0.0)));
                for k in (1..count).step_by(3) {
                    on.dress.push(Dress::Panel { u: [start(k) + 0.3 * wide, start(k) + 0.3 * wide + 1.4], v: [eaves - 1.7, eaves - 0.7], proud: 0.05, facing: Panels(0x6a7074) });
                }
            }
        }
        (Sort::Showroom, Part::Front) => {
            // glass from end to end, with a deep band of panels over it
            put(rows, 0.25, every(0.5), What::Window(Window { size: (0.94 * wide, fit(0, 0.25, 3.0)), glazing: Glazing::Lights(2, 0.0), joinery: 0x2b2d30, head: Head::Plain, sill: None }));
            for storey in 1..look.storeys {
                put(rows, foot(storey) + 1.0, every(0.5), What::Window(Window { size: (0.9 * wide, fit(storey, 1.0, 0.95)), glazing: Glazing::Lights(3, 0.0), joinery: 0x2b2d30, head: Head::Plain, sill: None }));
            }
        }
        (Sort::Showroom, _) => {
            put(rows, 2.4, every(0.5), What::Window(lights(1.8, fit(0, 2.4, 0.8), 2, 0.0)));
        }
        (_, Part::Blank) => {}
    }
    // gutters, and pipes down from them where one house meets the next
    if !matches!(look.sort, Sort::Shed | Sort::Showroom | Sort::Garage) && look.lie != Lie::Flat && part != Part::End {
        let iron = one(look.seed, 55.0, &[0x1d1e20, 0xe9e7df, 0x1d1e20, 0x4a4a4c]);
        on.dress.push(Dress::Gutter { up: eaves, color: iron, board: if matches!(look.sort, Sort::Terrace) { None } else { Some(look.joinery) } });
        if on.shops.is_empty() {
            let each = if matches!(look.sort, Sort::Terrace | Sort::Villa | Sort::Semi | Sort::PostWar) { 2 } else { 4 };
            on.dress.extend((0..=count).step_by(each).map(|k| Dress::Pipe { at: start(k).clamp(0.1, long - 0.1), from: 0.0, to: eaves, color: iron }));
        }
    }
    if side == 0 {
        on.dress.extend_from_slice(look.known.dress);
    }
    on
}

#[cfg(test)]
mod tests {
    use super::super::outlines_data::OUTLINES;
    use super::*;

    fn all() -> impl Iterator<Item = &'static Outline> {
        town::buildings().chain(OUTLINES.iter())
    }

    #[test]
    fn whats_known_is_of_a_building_there_is() {
        for known in KNOWN.iter().chain(town::KNOWN) {
            assert!(all().any(|outline| outline.id == known.id), "there's no building {}", known.id);
        }
        assert!(ABOUT.is_sorted_by_key(|about| about.id));
    }

    #[test]
    fn windows_and_doors_are_within_their_walls_and_clear_of_one_another() {
        let mut wrong = Vec::new();
        for outline in all() {
            let look = look(outline);
            let eaves = outline.eaves.max(2.3);
            let ground = eaves / look.storeys as f32;
            let floors: Vec<f32> = if look.storeys == 1 { vec![eaves - 0.1, eaves] } else { (0..look.storeys).map(|k| ground + (eaves - ground) * k as f32 / (look.storeys - 1) as f32).collect() };
            for part in [Part::Front, Part::Back, Part::End] {
                for long in [2.5, 4.0, 5.5, 7.0, 9.5, 14.0, 23.0, 41.0] {
                    let on = dressed(&look, part, 0, (long, 9.0), &floors, eaves);
                    let mut boxes: Vec<([f32; 2], [f32; 2])> = Vec::new();
                    for (up, at, what) in &on.rows {
                        let (wide, tall) = match what {
                            What::Window(window) => window.size,
                            What::Bay(bay) => (bay.wide, bay.tall),
                            What::Door { size, .. } | What::Way { size, .. } => *size,
                        };
                        boxes.extend(at.iter().map(|at| ([at - 0.5 * wide, at + 0.5 * wide], [*up, up + tall])));
                    }
                    for (k, (u, v)) in boxes.iter().enumerate() {
                        let over = !matches!(look.sort, Sort::Villa) && v[1] > eaves + 0.01;
                        let meets = boxes[k + 1..].iter().any(|(a, b)| u[0] < a[1] && u[1] > a[0] && v[0] < b[1] && v[1] > b[0]);
                        if u[0] < 0.0 || u[1] > long || over || meets {
                            wrong.push(format!("{} as {:?} {part:?} {long} m long, eaves {eaves}, {} storeys: {u:?} by {v:?}{}", outline.id, look.sort, look.storeys, if meets { " meets another" } else { "" }));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} of them: {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
    }
}
