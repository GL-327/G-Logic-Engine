//! The building's shell: floor, walls with their windows and shutters, and the roof, as the architect's photographs show it.
//!
//! The inside faces of the shell are `plan`'s, cream and plain. Outside them the walls differ along every street: the
//! heights and the places where stone, brick and grey panels meet come off the photographs and the laser scan's roofs.

use super::ground::surface;
use super::letters;
use super::looks::*;
use super::scene::{Fill, Frame, Gap, Scene, Skin};
use crate::shop::stuff;
use crate::shop::plan::*;
use glengine::glam::Vec3;
use glengine::physics::{Body, Shape};
use glengine::render::{Material, MeshData, Surface};
use glengine::Context;

/// Where the car park's way out opens in the north wall (x low, x high).
pub const EXIT: [f32; 2] = [-19.6, -14.6];

/// How thick a plain wall is, and the lowest the walls and slabs go (below anything dug).
const THICK: f32 = 0.45;
const LOW: f32 = -9.2;
/// The tops of plinths, the same as the mezzanine's floor: brick and louvres below, grey panels and windows above.
const PLINTH: f32 = MEZZANINE;
/// The lids and the walls' tops.
const TOP: f32 = EAVES;
/// Every opening's one width: 2.35 m, but for those in the brick on Crown Lane and the curtain walls. This and the heights below
/// are measured on the photographs, with each one's camera fitted to the laser scan's roofs and the mapped corners.
const WIDE: f32 = 2.35;
/// The corner tower: how far south it goes, where its stone stops, its windows' bottoms and tops and its louvres' tops.
const TOWER_SOUTH: f32 = -26.0;
const TOWER_STONE: f32 = 3.6;
const TOWER_GLASS: [f32; 2] = [3.9, 7.15];
const TOWER_LOUVRES: f32 = -0.9;
/// The windows between the towers on both streets, and the tops of the tall doors under them.
const LINK_GLASS: [f32; 2] = [4.35, 7.1];
const LINK_DOORS: f32 = 1.65;
/// Where the main roof meets the walls at the west and the east, its ridge is `RIDGE_X`.
const ROOF_WEST: f32 = -36.0;
const ROOF_EAST: f32 = 37.0;

const FLOORING: Material = Material::new(Vec3::new(0.7, 0.68, 0.62), 0.35, 0.0, Surface::Plain);
const FLOOR: Skin = Skin { outer: FLOORING, inner: FLOORING, edge: FLOORING };
const SLAB: Skin = Skin { outer: CONCRETE, inner: CONCRETE, edge: CONCRETE };

/// The height of the main roof's top at `x`.
pub fn roof_height(x: f32) -> f32 {
    let along = if x < RIDGE_X { (x - ROOF_WEST) / (RIDGE_X - ROOF_WEST) } else { 1.0 - (x - RIDGE_X) / (ROOF_EAST - RIDGE_X) };
    EAVES + (RIDGE - EAVES) * along.clamp(0.0, 1.0)
}

/// The ground at the foot of a wall at (x, z).
fn ground(x: f32, z: f32) -> f32 {
    surface(x, z)
}

fn gap(u: [f32; 2], v: [f32; 2], fill: Fill) -> Gap {
    Gap { u, v, fill }
}

fn window(middle: f32, width: f32, v: [f32; 2], lights: usize) -> Gap {
    gap([middle - 0.5 * width, middle + 0.5 * width], v, Fill::Window { lights, tempered: false })
}

/// Openings along a wall from `first`, `pitch` apart, `count` of them, up to `head` from the ground that `at` says is at their foot.
fn openings(first: f32, pitch: f32, count: usize, head: f32, at: impl Fn(f32) -> f32) -> Vec<Gap> {
    (0..count)
        .map(|k| {
            let from = first + pitch * k as f32;
            gap([from, from + WIDE], [at(from + 0.5 * WIDE) - 0.1, head], Fill::Open)
        })
        .collect()
}

/// What stands in an opening, from its top down.
#[derive(Clone, Copy)]
enum Row {
    /// So many panes side by side.
    Glass(usize),
    Panel,
    Louvre,
}

/// Fills an opening from `top` down with `rows`, each as far down as it says, with a dark line where two panels meet.
fn infill(s: &mut Scene, ctx: &mut Context, f: Frame, u: [f32; 2], top: f32, rows: &[(f32, Row)]) {
    const BACK: f32 = -0.17;
    let mut from = top;
    for &(foot, row) in rows {
        let v = [foot, from];
        match row {
            Row::Glass(lights) => {
                s.glaze(ctx, f, u, v, BACK, lights, false);
                s.line(ctx, f, u, v, [-THICK - 0.02, BACK - 0.07], CREAM);
            }
            Row::Panel => s.block(ctx, f, u, v, [BACK - 0.12, BACK + 0.04], PANELS, true),
            Row::Louvre => s.block(ctx, f, u, v, [BACK - 0.12, BACK + 0.03], LOUVRES, true),
        }
        if !matches!(row, Row::Glass(_)) {
            seam(s, f, u, [from - 0.012, from + 0.012], BACK + 0.045);
        }
        from = foot;
    }
}

/// The shadow where two panels meet.
fn seam(s: &mut Scene, f: Frame, u: [f32; 2], v: [f32; 2], w: f32) {
    s.quad([f.at(u[0], v[0], w), f.at(u[1], v[0], w), f.at(u[1], v[1], w), f.at(u[0], v[1], w)], f.out, FRAME);
}

/// The seams down a wall of panels, one either side of each window, and across it at the windows' feet and heads.
fn seams(s: &mut Scene, f: Frame, u: [f32; 2], v: [f32; 2], windows: &[Gap]) {
    let upright = |s: &mut Scene, at: f32| seam(s, f, [at - 0.007, at + 0.007], v, 0.004);
    let mut from = u[0];
    for window in windows {
        for at in [from + 0.5 * (window.u[0] - from), window.u[0] - 0.012, window.u[1] + 0.012] {
            upright(s, at);
        }
        from = window.u[1];
    }
    upright(s, 0.5 * (from + u[1]));
    if let Some(window) = windows.first() {
        for y in window.v {
            let mut from = u[0];
            for next in windows.iter().map(|w| w.u).chain([[u[1], u[1]]]) {
                seam(s, f, [from, next[0]], [y - 0.007, y + 0.007], 0.004);
                from = next[1];
            }
        }
    }
}

/// Stone piers drawn over a brick wall, between one door and the next.
fn piers(s: &mut Scene, ctx: &mut Context, f: Frame, doors: &[Gap]) {
    for pair in doors.windows(2) {
        let foot = pair[0].v[0].min(pair[1].v[0]);
        s.block(ctx, f, [pair[0].u[1], pair[1].u[0]], [foot, pair[0].v[1]], [0.0, 0.04], STONE_WALL, false);
    }
}

/// The ribs round the top of the corner tower, under its lid.
fn ribs(s: &mut Scene, ctx: &mut Context, f: Frame, u: [f32; 2]) {
    for k in 0..4 {
        let y = TOWER_GLASS[1] + 0.16 + 0.34 * k as f32;
        s.block(ctx, f, u, [y, y + 0.27], [0.0, 0.07], PANELS, false);
    }
}

/// A wedge of wall from the walls' tops up to the roof, between `x0` and `x1` at z from `z0` to `z1`.
fn gable(s: &mut Scene, ctx: &mut Context, x: [f32; 2], z: [f32; 2], [north, south]: [Material; 2]) {
    let mut cuts = vec![x[0]];
    if x[0] < RIDGE_X && RIDGE_X < x[1] {
        cuts.push(RIDGE_X);
    }
    cuts.push(x[1]);
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let points = [
            Vec3::new(a, TOP - 0.01, z[0]),
            Vec3::new(a, TOP - 0.01, z[1]),
            Vec3::new(b, TOP - 0.01, z[0]),
            Vec3::new(b, TOP - 0.01, z[1]),
            Vec3::new(a, roof_height(a), z[0]),
            Vec3::new(a, roof_height(a), z[1]),
            Vec3::new(b, roof_height(b), z[0]),
            Vec3::new(b, roof_height(b), z[1]),
        ];
        s.convex(ctx, &points, |n| if n.y > 0.5 { ROOF } else if n.z > 0.5 { south } else { north }, stuff::behind(if matches!(south.surface, Surface::Brickwork) { south } else { north }));
    }
}

/// A roof of sheet over `x` and `z`, in one or two slopes meeting at the ridge, 0.3 thick.
fn roof(s: &mut Scene, ctx: &mut Context, x: [f32; 2], z: [f32; 2]) {
    let mut cuts = vec![x[0]];
    if x[0] < RIDGE_X && RIDGE_X < x[1] {
        cuts.push(RIDGE_X);
    }
    cuts.push(x[1]);
    for pair in cuts.windows(2) {
        // laid in sheets, each as long as it's from one truss to the next and about as wide
        for [a, b] in lengths(pair[0], pair[1], 7.3) {
            for [z0, z1] in lengths(z[0], z[1], 7.0) {
                let at = |x: f32, z: f32, up: f32| Vec3::new(x, roof_height(x) + up, z);
                let points = [at(a, z0, 0.0), at(a, z1, 0.0), at(b, z0, 0.0), at(b, z1, 0.0), at(a, z0, -0.3), at(a, z1, -0.3), at(b, z0, -0.3), at(b, z1, -0.3)];
                s.convex(ctx, &points, |_| ROOF, stuff::ROOF);
            }
        }
    }
}

pub fn build(ctx: &mut Context, s: &mut Scene) {
    floor(ctx, s);
    shell(ctx, s);
    roofs(ctx, s);
    north(ctx, s);
    west(ctx, s);
    south(ctx, s);
    east(ctx, s);
}

/// `from` to `to` cut into equal lengths of about `each`.
pub fn lengths(from: f32, to: f32, each: f32) -> impl Iterator<Item = [f32; 2]> {
    let count = ((to - from) / each).round().max(1.0);
    (0..count as usize).map(move |k| [from + (to - from) * k as f32 / count, from + (to - from) * (k + 1) as f32 / count])
}

/// The sales floor's slab, with the lift's shaft cut out of it.
fn floor(ctx: &mut Context, s: &mut Scene) {
    let lift = (LIFT.x - 1.4, LIFT.z - 1.4, LIFT.x + 1.4, LIFT.z + 1.4);
    let pieces = [
        (WEST, NORTH, lift.0, lift.3),
        (lift.2, NORTH, EAST, lift.3),
        (WEST, lift.3, EAST, SOUTH + 0.8),
    ];
    // poured a bay at a time, about as far apart as the car park's columns
    const POURED: f32 = 7.5;
    for (x0, z0, x1, z1) in pieces {
        for [x0, x1] in lengths(x0, x1, POURED) {
            for [z0, z1] in lengths(z0, z1, POURED) {
                s.cuboid(ctx, Vec3::new(x0, -0.5, z0), Vec3::new(x1, -0.02, z1), SLAB, true);
                s.cuboid(ctx, Vec3::new(x0, -0.02, z0), Vec3::new(x1, 0.0, z1), FLOOR, false);
            }
        }
    }
    // the shaft's walls come down to the car park
    s.cuboid(ctx, Vec3::new(lift.0, CAR_PARK[0], lift.1), Vec3::new(lift.2, -0.02, lift.1 + 0.2), SLAB, true);
}

/// The walls round the sales floor, warehouse and yard, plain: what is outside them is added in `north`, `west`...
fn shell(ctx: &mut Context, s: &mut Scene) {
    let t = THICK;
    // west, from the tower south
    let f = Frame::west(WEST - t, TOWER_SOUTH);
    let windows = west_windows();
    let end = 43.0 + t - TOWER_SOUTH;
    s.punch(ctx, f, [0.0, end], [LOW, TOP], [-t, 0.0], PANEL_WALL, &windows);
    seams(s, f, [0.0, end], [PLINTH, TOP], &windows);
    s.block(ctx, f, [end, 48.5 - TOWER_SOUTH], [LOW, 4.0], [-t, 0.0], BRICK_WALL, true);
    // back wall, and the walls round the yard and the wing
    // with openings at the car park's two floors: the way in from Bell Street runs north through the back wall to the ramp, and
    // the floors go on east into the wing through the yard's east wall
    let cars = |from: f32, to: f32, level: usize| gap([from, to], [CAR_PARK[level], CAR_PARK[level] + 3.3], Fill::Open);
    let f = Frame::north(WEST, BACK_WALL);
    s.punch(ctx, f, [0.0, YARD_EAST - WEST], [LOW, TOP], [-t, 0.0], BRICK_BEHIND, &[cars(0.5 - WEST, 6.5 - WEST, 0), cars(-6.0 - WEST, 0.0 - WEST, 1), gap([STAFF_DOORS.x - 0.5 * STAFF_WIDTH - WEST, STAFF_DOORS.x + 0.5 * STAFF_WIDTH - WEST], [0.0, 2.1], Fill::Open)]);
    let f = Frame::east(YARD_EAST - t, BACK_WALL + t);
    let along = SOUTH + t - BACK_WALL - t;
    s.punch(ctx, f, [0.0, along], [LOW, TOP], [0.0, t], BRICK_BEHIND, &[cars(26.0 - BACK_WALL - t, 36.0 - BACK_WALL - t, 0), cars(36.0 - BACK_WALL - t, 42.0 - BACK_WALL - t, 1)]);
    // east wall: the mall's, with the two ways through
    let f = Frame::east(EAST, NORTH);
    let doors = [
        gap([WAY_IN.z - 0.5 * DOOR_WIDTH - NORTH, WAY_IN.z + 0.5 * DOOR_WIDTH - NORTH], [0.0, DOOR_HEIGHT], Fill::Open),
        gap([WAY_OUT.z - 0.5 * DOOR_WIDTH - NORTH, WAY_OUT.z + 0.5 * DOOR_WIDTH - NORTH], [0.0, DOOR_HEIGHT], Fill::Open),
        gap([COBBLER.0.y + 0.15 - NORTH, COBBLER.1.y - 0.15 - NORTH], [0.0, 2.65], Fill::Open),
        // the car park's door into the lobby
        gap([26.0 - NORTH, 34.0 - NORTH], [CAR_PARK[0], CAR_PARK[0] + 3.3], Fill::Open),
    ];
    s.punch(ctx, f, [0.0, SOUTH + t - NORTH], [LOW, TOP], [0.0, t], Skin { outer: Material::new(Vec3::new(0.78, 0.77, 0.73), 0.7, 0.0, Surface::Plain), ..PLAIN }, &doors);
    // the wing's south wall, and the warehouse's
    s.cuboid(ctx, Vec3::new(YARD_EAST, LOW, SOUTH), Vec3::new(EAST + t, TOP, SOUTH + t), BRICK_WALL, true);
    s.cuboid(ctx, Vec3::new(SOUTH_TOWER_EAST, LOW, 43.0), Vec3::new(YARD_WEST, TOP, 43.0 + t), BRICK_WALL, true);
}

fn west_windows() -> Vec<Gap> {
    // along the west wall from the corner tower: seven over the plinth to z = 0, then the four between the stone towers
    let mut gaps: Vec<Gap> = (0..7).map(|k| window(2.4 + 3.5 * k as f32, WIDE, LINK_GLASS, 2)).collect();
    gaps.extend((0..4).map(|k| window(-TOWER_SOUTH + 7.5 + 6.2 * k as f32 + 3.0, WIDE, LINK_GLASS, 2)));
    gaps
}

fn roofs(ctx: &mut Context, s: &mut Scene) {
    // the main roof over the sales floor, the wing and the warehouse
    roof(s, ctx, [WEST - THICK, EAST + THICK], [NORTH - THICK, BACK_WALL + THICK]);
    roof(s, ctx, [YARD_EAST, EAST + THICK], [BACK_WALL + THICK, SOUTH + THICK]);
    roof(s, ctx, [WEST - THICK, YARD_WEST], [BACK_WALL + THICK, 43.0 + THICK]);
    // the lorry yard's, flat and low
    let low = Vec3::new(YARD_WEST, YARD_ROOF - 0.3, BACK_WALL + THICK);
    s.cuboid(ctx, low, Vec3::new(YARD_EAST, YARD_ROOF, 45.0), ROOFING, true);
    // walls up to the roof's edge on the ridge's side, and over those inside
    gable(s, ctx, [WEST - THICK, 3.2], [NORTH - THICK, NORTH], [PANEL, CREAM]);
    gable(s, ctx, [3.2, EAST + THICK], [NORTH - THICK, NORTH], [SHOP_BRICK, CREAM]);
    // metal along the tops of the walls on the street
    let at = |x: f32, up: f32, z: f32| Vec3::new(x, roof_height(x) + up, NORTH - THICK + z);
    let points: Vec<Vec3> = [3.2, EAST + THICK].into_iter().flat_map(|x| [at(x, -0.02, -0.1), at(x, 0.12, -0.1), at(x, -0.02, 0.5), at(x, 0.12, 0.5)]).collect();
    s.convex(ctx, &points, |_| PANEL, stuff::SHEET);
    s.cuboid(ctx, Vec3::new(-25.6, TOP, -39.62), Vec3::new(3.3, TOP + 0.12, -38.9), PANELS, true);
    s.cuboid(ctx, Vec3::new(WEST - THICK - 0.12, TOP, TOWER_SOUTH + 1.5), Vec3::new(WEST, TOP + 0.12, 43.0), PANELS, true);
    gable(s, ctx, [WEST, YARD_EAST], [BACK_WALL, BACK_WALL + 0.12], [CREAM; 2]);
    gable(s, ctx, [YARD_EAST - 0.12, YARD_EAST], [BACK_WALL, SOUTH], [CREAM; 2]);
    gable(s, ctx, [YARD_EAST, EAST + THICK], [SOUTH, SOUTH + THICK], [CREAM, SHOP_BRICK]);
}

/// Everything on the north side, from the tower in the west to the mall's stone bay.
fn north(ctx: &mut Context, s: &mut Scene) {
    // the corner tower: stone and louvres as high as the first floor, dark panels and windows above it, a lid on top, and at the
    // end of its north face a stair behind glass from the street to the roof
    const FACE: f32 = 8.4;
    const ACROSS: f32 = 12.4;
    let f = Frame::north(-38.0, -45.0);
    let foot = ground(-32.0, -45.5);
    let louvres = gap([1.0, 1.0 + WIDE], [foot - 0.1, TOWER_LOUVRES], Fill::Open);
    s.punch(ctx, f, [0.0, FACE], [LOW, TOWER_STONE], [-THICK, 0.0], STONE_WINDOWS, &[louvres]);
    infill(s, ctx, f, louvres.u, TOWER_LOUVRES, &[(foot + 2.6, Row::Louvre), (foot + 1.7, Row::Panel), (foot - 0.1, Row::Louvre)]);
    s.block(ctx, f, [THICK, FACE], [LOW, PLINTH], [-6.55, -THICK], STONE_WALL, true);
    let windows = [1.0, 4.45].map(|u| gap([u, u + WIDE], TOWER_GLASS, Fill::Window { lights: 2, tempered: false }));
    s.punch(ctx, f, [0.0, FACE], [TOWER_STONE, TOP], [-THICK, 0.0], PANEL_WALL, &windows);
    seams(s, f, [0.0, FACE], [TOWER_STONE, TOWER_GLASS[1] + 0.16], &windows);
    ribs(s, ctx, f, [-0.07, ACROSS + 0.07]);
    // its west side, over the stone that fills the sales floor's wall: panels right down to the ground for the last of it
    const STONE_END: f32 = 15.4;
    let end = TOWER_SOUTH + 45.0;
    let f = Frame::west(-38.0, -45.0);
    let louvres = openings(1.2, 3.5, 4, TOWER_LOUVRES, |u| ground(-38.5, -45.0 + u));
    s.punch(ctx, f, [THICK, STONE_END], [LOW, TOWER_STONE], [-THICK, 0.0], STONE_WINDOWS, &louvres);
    for louvre in &louvres {
        infill(s, ctx, f, louvre.u, louvre.v[1], &[(louvre.v[0] + 2.7, Row::Louvre), (louvre.v[0] + 1.8, Row::Panel), (louvre.v[0], Row::Louvre)]);
    }
    s.block(ctx, f, [STONE_END, end], [LOW, TOWER_STONE], [-THICK, 0.0], PANEL_WALL, true);
    s.block(ctx, f, [6.55, end], [LOW, PLINTH], [-2.6, -THICK], STONE_WALL, true);
    let windows: Vec<Gap> = (0..4).map(|k| window(1.2 + 0.5 * WIDE + 3.5 * k as f32, WIDE, TOWER_GLASS, 2)).collect();
    s.punch(ctx, f, [THICK, end], [TOWER_STONE, TOP], [-THICK, 0.0], PANEL_WALL, &windows);
    seams(s, f, [0.0, end], [TOWER_STONE, TOWER_GLASS[1] + 0.16], &windows);
    for v in [-3.4, -1.1, 1.2] {
        seam(s, f, [STONE_END, end], [v - 0.007, v + 0.007], 0.004);
    }
    ribs(s, ctx, f, [-0.07, end + 0.07]);
    // its east side and its south end
    let f = Frame::east(-38.0 + ACROSS, -45.0);
    s.block(ctx, f, [0.0, 6.0], [LOW, TOP], [-0.45, 0.0], PANEL_WALL, true);
    ribs(s, ctx, f, [-0.07, 5.5]);
    let f = Frame::south(-38.0, TOWER_SOUTH);
    s.block(ctx, f, [0.0, 2.15], [LOW, TOP], [-THICK, 0.0], PANEL_WALL, true);
    ribs(s, ctx, f, [-0.07, 2.15]);
    // the lid, 1.5 m past the walls on the three sides: thin at its edge, dark underneath
    s.cuboid(ctx, Vec3::new(-39.5, TOP, -46.5), Vec3::new(-24.1, TOP + 0.3, TOWER_SOUTH + 1.5), DARK, true);
    // the floor of the mezzanine, over the stone
    s.cuboid(ctx, Vec3::new(-38.0, PLINTH - 0.01, -45.0), Vec3::new(-38.0 + FACE, PLINTH, -38.0), FLOOR, false);

    // the stair: the floors and a rear wall showing through the glass, and a door at its foot
    let f = Frame::north(-38.0 + FACE, -45.0);
    let wide = [0.0, ACROSS - FACE];
    let foot = ground(-27.0, -45.5);
    for pair in [-3.1, -0.85, 1.6, 3.55, 5.1, 6.4, TOP - 1.0].windows(2) {
        s.glaze(ctx, f, wide, [pair[0], pair[1]], -0.2, 2, false);
    }
    s.block(ctx, f, wide, [TOP - 1.0, TOP], [-0.3, -0.05], PANEL_WALL, true);
    s.glaze(ctx, f, [0.0, 2.5], [foot - 0.1, -3.1], -0.2, 2, true);
    s.block(ctx, f, [2.5, wide[1]], [LOW, -3.1], [-0.3, -0.13], LOUVRES, true);
    for floor in [CAR_PARK[0], 0.0, PLINTH] {
        s.block(ctx, f, wide, [floor - 0.25, floor], [-4.0, -0.4], SLAB, floor > 0.0);
        s.block(ctx, f, wide, [floor, floor + 1.0], [-0.55, -0.5], Skin { outer: INDOORS, inner: INDOORS, edge: FRAME }, false);
    }
    s.block(ctx, f, wide, [LOW, TOP], [-4.1, -3.95], Skin { outer: INDOORS, ..PLAIN }, true);
    s.block(ctx, f, wide, [LOW, PLINTH], [-6.55, -4.1], STONE_WALL, true);
    s.block(ctx, f, [-0.12, 0.0], [LOW, TOP], [-4.1, -THICK], PLAIN, true);

    // from the tower to the end of the plinth: brick with tall doors between stone piers, the car park's way out beside the
    // tower, then dark panels and a row of windows
    const LINK: f32 = -38.0 + ACROSS;
    let long = 3.2 - LINK;
    let f = Frame::north(LINK, -39.5);
    let foot = |u: f32| ground(LINK + u, -40.0);
    let lane = [EXIT[0] - LINK, EXIT[1] - LINK];
    let road = foot(0.5 * (lane[0] + lane[1]));
    let exit = gap(lane, [road - 0.1, road + 3.1], Fill::Open);
    let doors = openings(lane[1] + 0.6, 3.9, 4, LINK_DOORS, foot);
    let all: Vec<Gap> = [exit].into_iter().chain(doors.iter().copied()).collect();
    s.punch(ctx, f, [0.0, long], [LOW, PLINTH], [-1.5, 0.0], BRICK_WINDOWS, &all);
    for door in &doors {
        infill(s, ctx, f, door.u, door.v[1], &[(door.v[0] + 4.4, Row::Panel), (door.v[0] + 2.3, Row::Panel), (door.v[0], Row::Panel)]);
        seam(s, f, [door.u[0] + 0.5 * WIDE - 0.008, door.u[0] + 0.5 * WIDE + 0.008], [door.v[0], door.v[0] + 2.3], -0.12);
    }
    piers(s, ctx, f, &doors);
    way_out(s, ctx, f, lane, road);
    let windows: Vec<Gap> = (0..7).map(|k| window(2.0 + 0.5 * WIDE + 3.88 * k as f32, WIDE, LINK_GLASS, 2)).collect();
    s.punch(ctx, f, [0.0, long], [PLINTH, TOP], [-THICK, 0.0], PANEL_WALL, &windows);
    seams(s, f, [0.0, long], [PLINTH, TOP], &windows);
    // where it steps back to the brick
    let f = Frame::east(3.2, -39.5);
    s.block(ctx, f, [0.0, 1.05], [LOW, TOP], [-0.45, 0.0], BRICK_WALL, true);

    // the brick wall of the sales floor, with six tall strips of glass and panels in it: the western two and the one with the
    // fire doors, next to the stone bay, reach higher
    const STRIP: f32 = 2.45;
    let f = Frame::north(3.2, NORTH - THICK);
    let foot = |u: f32| ground(3.2 + u, -39.0);
    let strips: Vec<Gap> = [(6.8, 6.55), (12.0, 6.55), (17.2, 4.1), (22.4, 4.1), (27.6, 4.1), (32.75, 6.5)]
        .into_iter()
        .map(|(x, head)| gap([x - 3.2 - 0.5 * STRIP, x - 3.2 + 0.5 * STRIP], [foot(x - 3.2) - 0.1, head], Fill::Open))
        .collect();
    s.punch(ctx, f, [0.0, 33.4], [LOW, TOP], [-THICK, 0.0], BRICK_WINDOWS, &strips);
    for (k, strip) in strips.iter().enumerate() {
        let (down, head) = (strip.v[0], strip.v[1]);
        let rows = match k {
            0 | 1 => vec![(3.5, Row::Glass(1)), (0.4, Row::Glass(1)), (-1.5, Row::Panel), (down + 1.9, Row::Panel), (down, Row::Panel)],
            5 => vec![(5.2, Row::Glass(1)), (3.9, Row::Panel), (2.65, Row::Panel), (1.35, Row::Glass(1)), (0.1, Row::Panel), (down + 2.2, Row::Panel), (down, Row::Panel)],
            _ => vec![(2.4, Row::Glass(1)), (0.4, Row::Glass(1)), (-1.5, Row::Panel), (down + 1.9, Row::Panel), (down, Row::Panel)],
        };
        infill(s, ctx, f, strip.u, head, &rows);
    }
    // the fire doors: two leaves, a lamp over them
    let doors = strips[5];
    let middle = 0.5 * (doors.u[0] + doors.u[1]);
    seam(s, f, [middle - 0.008, middle + 0.008], [doors.v[0], doors.v[0] + 2.2], -0.12);
    s.block(ctx, f, [middle - 0.2, middle + 0.2], [doors.v[0] + 2.3, doors.v[0] + 2.38], [-0.13, -0.02], PLAIN, false);
    // and a round blue sign on each to keep them shut
    let mut signs = MeshData::default();
    for side in [-0.42, 0.42] {
        let at = f.at(middle + side, doors.v[0] + 1.62, -0.118);
        super::mall::disc(&mut signs, at, 0.09, f.out, 16, Material::new(Vec3::new(0.01, 0.07, 0.35), 0.4, 0.0, Surface::Plain));
        super::mall::disc(&mut signs, at + f.out * 0.002, 0.035, f.out, 12, Material::new(Vec3::splat(0.75), 0.5, 0.0, Surface::Plain));
    }
    s.draw(f.at(middle, doors.v[0], 0.0), &signs);
}

/// The car park's way out: louvres over it, a yellow and black bar at the height that's allowed, a no-entry sign, and a low brick wall
/// down each side of the lane.
fn way_out(s: &mut Scene, ctx: &mut Context, f: Frame, lane: [f32; 2], road: f32) {
    const YELLOW: Material = Material::new(Vec3::new(0.72, 0.5, 0.01), 0.5, 0.0, Surface::Plain);
    const BLACK: Material = Material::new(Vec3::new(0.012, 0.012, 0.013), 0.5, 0.0, Surface::Plain);
    const RED: Material = Material::new(Vec3::new(0.6, 0.012, 0.015), 0.4, 0.0, Surface::Plain);
    let middle = 0.5 * (lane[0] + lane[1]);
    s.block(ctx, f, [lane[0] - 0.65, lane[1] + 0.6], [road + 3.1, LINK_DOORS], [0.0, 0.04], STONE_WALL, false);
    s.block(ctx, f, [middle - 0.5 * WIDE, middle + 0.5 * WIDE], [road + 3.35, LINK_DOORS], [0.0, 0.07], LOUVRES, false);
    for u in [[lane[0] - 0.65, lane[0]], [lane[1], lane[1] + 0.6]] {
        s.block(ctx, f, u, [road - 0.1, road + 3.1], [0.0, 0.04], STONE_WALL, false);
    }
    let bar = [road + 2.5, road + 2.78];
    s.block(ctx, f, lane, bar, [0.08, 0.14], Skin { outer: YELLOW, inner: BLACK, edge: BLACK }, true);
    let mut u = lane[0] + 0.1;
    while u + 0.5 < lane[1] {
        s.quad([f.at(u, bar[0], 0.143), f.at(u + 0.2, bar[0], 0.143), f.at(u + 0.44, bar[1], 0.143), f.at(u + 0.24, bar[1], 0.143)], f.out, BLACK);
        u += 0.52;
    }
    // the sign's on the pier to the left of it, as you'd drive in
    let (u, v) = (lane[1] + 0.3, road + 2.0);
    s.block(ctx, f, [u - 0.28, u + 0.28], [v - 0.36, v + 0.36], [0.04, 0.06], PLAIN, false);
    let round: Vec<Vec3> = (0..20).map(|k| { let turn = std::f32::consts::TAU * k as f32 / 20.0; f.at(u + 0.24 * turn.cos(), v + 0.06 + 0.24 * turn.sin(), 0.063) }).collect();
    let mut mesh = MeshData::default();
    mesh.add_polygon(&round, f.out, RED);
    s.draw(f.at(u, v, 0.0), &mesh);
    s.quad([f.at(u - 0.17, v + 0.02, 0.066), f.at(u + 0.17, v + 0.02, 0.066), f.at(u + 0.17, v + 0.1, 0.066), f.at(u - 0.17, v + 0.1, 0.066)], f.out, CREAM);
    for u in [lane[0] - 0.6, lane[1] + 0.25] {
        s.block(ctx, f, [u, u + 0.34], [road - 0.6, road + 1.05], [0.05, 4.4], BRICK_WALL, true);
        s.block(ctx, f, [u - 0.03, u + 0.37], [road + 1.05, road + 1.13], [0.05, 4.43], COPINGS, false);
    }
}

fn west(ctx: &mut Context, s: &mut Scene) {
    // from the corner tower south to z = 0: a brick plinth with six tall doors between stone piers, 2 m proud of the panels
    let f = Frame::west(WEST - 2.4, TOWER_SOUTH);
    let foot = |u: f32| ground(WEST - 2.6, TOWER_SOUTH + u);
    let doors = openings(1.8, 3.65, 6, LINK_DOORS + 0.1, foot);
    s.punch(ctx, f, [0.0, -TOWER_SOUTH], [LOW, PLINTH], [-2.0, 0.0], BRICK_WINDOWS, &doors);
    for door in &doors {
        infill(s, ctx, f, door.u, door.v[1], &[(-0.4, Row::Panel), (-2.4, Row::Panel), (door.v[0], Row::Louvre)]);
    }
    piers(s, ctx, f, &doors);
    s.block(ctx, f, [0.0, -TOWER_SOUTH], [PLINTH, PLINTH + 0.1], [-0.35, 0.06], DARK, false);

    // the first stone tower, z 0 to 7.5: louvres, then a window above them that goes on round its south corner
    stone_tower(ctx, s, 0.0, 7.5, 3, 1.5);
    // between the towers: brick and more doors, and panels above (the shell's windows are in `shell`)
    let f = Frame::west(WEST - THICK, 7.5);
    let foot = |u: f32| ground(WEST - 1.0, 7.5 + u);
    s.block(ctx, f, [0.0, 25.5], [LOW, PLINTH], [0.0, 0.06], BRICK_WALL, false);
    let doors = openings(1.0, 4.2, 6, LINK_DOORS, foot);
    for door in &doors {
        s.block(ctx, f, door.u, [door.v[0], -0.4], [0.0, 0.09], LOUVRES, false);
        s.block(ctx, f, door.u, [-0.4, door.v[1]], [0.0, 0.1], PANELS, false);
    }
    for pair in doors.windows(2) {
        s.block(ctx, f, [pair[0].u[1], pair[1].u[0]], [pair[0].v[0], LINK_DOORS], [0.0, 0.1], STONE_WALL, false);
    }
    // the second, z 33 to 43, its window as wide again round the corner, with the sign over it
    stone_tower(ctx, s, 33.0, 10.0, 5, 7.6);
    // the brick box at the south-west corner, 4 m high, with three panels let into it and stone along its top
    let f = Frame::west(-34.2, 43.0);
    s.block(ctx, f, [0.0, 15.5], [LOW, 4.0], [-11.7, 0.0], BRICK_WALL, true);
    const LET_IN: [[f32; 2]; 3] = [[2.1, 4.9], [6.5, 9.3], [10.9, 13.7]];
    const HEADS: f32 = 1.8;
    s.block(ctx, f, [0.0, 15.62], [HEADS, 4.0], [0.0, 0.12], BRICK_WALL, false);
    let mut from = 0.0;
    for next in LET_IN.into_iter().chain([[15.62, 15.62]]) {
        s.block(ctx, f, [from, next[0]], [LOW, HEADS], [0.0, 0.12], BRICK_WALL, false);
        s.block(ctx, f, next, [HEADS - 0.09, HEADS], [0.0, 0.06], BRICK_WALL, false);
        from = next[1];
    }
    s.block(ctx, f, [-0.02, 15.7], [4.0, 4.1], [-11.75, 0.18], COPINGS, false);
    tree_wall(ctx, s);
}

/// South of the box: a wall set back from it as far as a pier, then on in dark stone (its line is OpenStreetMap's, its height
/// photograph 31's), and hung on the brick a tree cut out of black steel plate. The real one is somebody's work, so this is one of
/// our own like it, as big as the wall lets it be.
fn tree_wall(ctx: &mut Context, s: &mut Scene) {
    // the middle of a limb at each place along it, and how thick it is there
    type Limb = &'static [(f32, f32, f32)];
    const HIGH: f32 = 2.7;
    const RUBBLE: Material = Material::new(Vec3::new(0.16, 0.15, 0.14), 0.95, 0.0, Surface::Ashlar);
    let f = Frame::west(-31.9, 58.5);
    for u in lengths(0.0, 12.4, 6.2) {
        s.block(ctx, f, u, [LOW, HIGH], [-0.35, 0.0], BRICK_WALL, true);
    }
    s.block(ctx, f, [0.0, 12.4], [HIGH, HIGH + 0.09], [-0.4, 0.06], COPINGS, false);
    s.block(ctx, f, [12.4, 13.5], [LOW, HIGH + 0.5], [-0.35, 0.24], BRICK_WALL, true);
    s.block(ctx, f, [12.34, 13.56], [HIGH + 0.5, HIGH + 0.62], [-0.41, 0.3], COPINGS, false);
    for u in lengths(13.5, 28.5, 7.5) {
        s.block(ctx, f, u, [LOW, HIGH - 0.3], [-0.45, -0.05], Skin { outer: RUBBLE, inner: RUBBLE, edge: RUBBLE }, true);
    }
    let foot = ground(-32.5, 64.5);
    // each from its root to its end: along the wall and up from its foot
    let limbs: [&[Limb]; 4] = [
        // the big tree, right of the middle, forking low down, one arm of it up and across to the far corner
        &[
            &[(8.9, -0.2, 2.1), (8.6, 0.6, 1.6), (8.2, 1.3, 1.35), (7.4, 2.0, 1.15), (6.4, 2.6, 0.98), (5.3, 3.15, 0.85), (4.3, 3.7, 0.72), (3.2, 4.2, 0.66), (2.0, 4.6, 0.6), (0.9, 4.85, 0.62), (0.05, 4.95, 0.7)],
            &[(5.4, 3.1, 0.6), (5.1, 3.75, 0.42), (5.05, 4.25, 0.46)],
            &[(5.9, 2.9, 0.5), (6.0, 3.5, 0.34), (5.85, 3.95, 0.36)],
            &[(6.6, 2.6, 0.45), (6.9, 3.2, 0.3), (7.5, 4.0, 0.62)],
            &[(4.1, 3.8, 0.5), (3.85, 4.5, 0.36), (3.5, 5.1, 0.3)],
            &[(4.9, 3.4, 0.3), (4.6, 4.2, 0.6), (4.75, 5.1, 1.0)],
            &[(2.6, 4.4, 0.3), (2.35, 3.9, 0.14), (1.9, 3.65, 0.06)],
            &[(1.5, 4.7, 0.3), (1.2, 4.15, 0.12), (1.3, 3.8, 0.05)],
            &[(0.7, 4.8, 0.3), (0.5, 4.2, 0.12), (0.1, 4.0, 0.06)],
            &[(3.6, 4.0, 0.2), (3.0, 3.5, 0.1), (2.75, 3.4, 0.05)],
        ],
        &[
            &[(8.6, 1.0, 1.4), (9.4, 1.8, 1.1), (10.1, 2.6, 0.95), (10.8, 3.5, 0.9), (11.6, 4.4, 1.0), (12.3, 5.1, 1.1)],
            &[(7.4, 2.0, 1.0), (7.8, 2.8, 0.8), (8.5, 3.4, 0.66), (9.2, 3.75, 0.6)],
            &[(10.1, 2.7, 0.6), (11.0, 2.95, 0.42), (12.2, 2.95, 0.5)],
            &[(9.6, 2.0, 0.36), (9.15, 2.6, 0.16), (9.2, 3.1, 0.08)],
            &[(8.9, 0.2, 0.7), (9.8, 0.7, 0.5), (10.9, 1.1, 0.9), (12.0, 1.6, 1.3), (12.3, 2.4, 0.5)],
            &[(11.0, 1.2, 0.3), (10.7, 1.9, 0.14), (11.4, 2.4, 0.08)],
        ],
        // what fills the top right: a mass of leaves and a tangle of thin boughs hanging out of it
        &[
            &[(12.3, 4.6, 1.3), (11.3, 4.75, 1.5), (10.2, 4.9, 1.2), (9.6, 5.0, 0.7), (9.0, 5.1, 0.4)],
            &[(10.3, 4.4, 0.6), (9.2, 4.0, 0.3), (8.1, 4.0, 0.24), (7.1, 4.1, 0.24), (6.5, 4.45, 0.2), (6.55, 4.95, 0.16), (7.2, 5.15, 0.14), (8.0, 4.95, 0.12)],
            &[(9.9, 4.6, 0.4), (8.9, 4.7, 0.3), (8.2, 4.95, 0.24), (7.6, 5.2, 0.2)],
            &[(8.4, 4.05, 0.2), (8.1, 4.5, 0.16), (8.6, 4.85, 0.12), (9.1, 4.6, 0.12)],
            &[(7.4, 4.1, 0.16), (7.5, 4.6, 0.12), (7.2, 5.1, 0.08)],
            &[(9.0, 4.0, 0.2), (8.7, 3.6, 0.1), (8.9, 3.3, 0.05)],
            &[(10.7, 4.3, 0.5), (10.3, 3.7, 0.2), (10.5, 3.3, 0.08)],
        ],
        // the stump, left of the middle, with a low bough and what's growing on it
        &[
            &[(6.1, -0.2, 1.5), (5.8, 0.5, 1.05), (5.6, 1.2, 0.85), (5.65, 2.0, 0.78), (5.8, 2.75, 0.95)],
            &[(5.6, 0.4, 0.7), (4.7, 1.0, 0.5), (3.7, 1.35, 0.62), (2.6, 1.35, 0.8), (1.4, 1.3, 0.9), (0.1, 1.3, 1.0)],
            &[(6.1, 0.8, 0.2), (6.7, 1.5, 0.18), (7.6, 1.85, 0.3)],
            &[(4.9, 0.95, 0.3), (4.6, 1.7, 0.16), (5.1, 2.0, 0.08)],
            &[(3.9, 1.4, 0.4), (3.6, 2.0, 0.24), (3.9, 2.4, 0.08)],
            &[(3.0, 1.5, 0.4), (3.1, 2.0, 0.2), (2.85, 2.4, 0.1)],
            &[(2.1, 1.6, 0.4), (1.8, 2.2, 0.26), (2.5, 3.2, 0.12)],
            &[(1.3, 1.6, 0.4), (1.1, 2.2, 0.2), (0.85, 2.9, 0.08)],
            &[(0.5, 1.6, 0.3), (0.35, 2.4, 0.2), (0.12, 3.2, 0.16)],
        ],
    ];
    for tree in limbs {
        let mut mesh = MeshData::default();
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for limb in tree {
            for (k, pair) in limb.windows(2).enumerate() {
                let [a, b] = [pair[0], pair[1]].map(|(u, v, thick)| (glengine::glam::Vec2::new(u, v), 0.38 * thick));
                let across = (b.0 - a.0).perp().normalize_or_zero();
                let corners = [a.0 - across * a.1, b.0 - across * b.1, b.0 + across * b.1, a.0 + across * a.1];
                let at = |p: glengine::glam::Vec2, w: f32| f.at(p.x.clamp(0.05, 12.3), (foot + p.y).min(HIGH - 0.03), w);
                letters::face(&mut mesh, corners.map(|p| at(p, 0.1)), f.out, BLACK_STEEL);
                for (p, q) in [(corners[0], corners[1]), (corners[2], corners[3])] {
                    letters::face(&mut mesh, [at(p, 0.1), at(q, 0.1), at(q, 0.088), at(p, 0.088)], f.along * (p - (a.0 + b.0) * 0.5).x + Vec3::Y * (p - (a.0 + b.0) * 0.5).y, BLACK_STEEL);
                }
                // rounded where one length of it meets the next
                if k + 2 < limb.len() {
                    let round: Vec<Vec3> = (0..10).map(|k| at(b.0 + glengine::glam::Vec2::from_angle(k as f32 * 0.6283) * b.1 * 0.97, 0.1)).collect();
                    mesh.add_polygon(&round, f.out, BLACK_STEEL);
                }
                for p in corners {
                    (low, high) = (low.min(at(p, 0.088)), high.max(at(p, 0.1)));
                }
            }
        }
        let body = Body::new_static(Shape::cuboid((high - low) * 0.5)).with_position((low + high) * 0.5);
        s.solid_as(ctx, body, &mesh, stuff::PLATE);
    }
}

/// The east end of the second stone tower's south face, over the brick box.
const SOUTH_TOWER_EAST: f32 = -28.2;

/// A stone tower on the west wall from z = `z` for `length`, standing out 2 m: louvred doors at its foot, over them a window of
/// `lights` panes that goes on `round` its south corner, and a dark band and a lid along its top.
fn stone_tower(ctx: &mut Context, s: &mut Scene, z: f32, length: f32, lights: usize, round: f32) {
    const GLASS: [f32; 2] = [4.15, 7.45];
    const STONE: f32 = TOP + 0.05;
    let face = WEST - THICK - 2.0;
    let f = Frame::west(face, z);
    let foot = |u: f32| ground(face - 0.5, z + u);
    let count = ((length - 1.0) / 3.2) as usize;
    let doors = openings(0.5 * (length - 3.0 * count as f32 + 3.0 - WIDE), 3.0, count, 1.75, foot);
    s.punch(ctx, f, [0.0, length], [LOW, PLINTH], [-2.0, 0.0], STONE_WINDOWS, &doors);
    for door in &doors {
        infill(s, ctx, f, door.u, door.v[1], &[(-0.4, Row::Panel), (door.v[0] + 1.0, Row::Panel), (door.v[0], Row::Louvre)]);
    }
    let glass = gap([1.6, length - 0.05], GLASS, Fill::Window { lights, tempered: false });
    s.punch(ctx, f, [0.0, length], [PLINTH, STONE], [-THICK, 0.0], STONE_WINDOWS, &[glass]);
    s.block(ctx, f, [0.0, THICK], [PLINTH, STONE], [-2.0, 0.0], STONE_WALL, true);
    // the south side: no deeper than the tower stands out, but for the second, which goes on over the brick box
    let deep = if round > 2.0 { SOUTH_TOWER_EAST - face } else { 2.0 };
    let f = Frame::south(face, z + length);
    let glass = gap([0.05, round], GLASS, Fill::Window { lights: ((round / 0.95) as usize).max(2), tempered: false });
    s.punch(ctx, f, [0.0, deep], [PLINTH, STONE], [-THICK, 0.0], STONE_WINDOWS, &[glass]);
    s.block(ctx, f, [0.0, deep], [LOW, PLINTH], [-THICK, 0.0], STONE_WALL, true);
    let (low, high) = (Vec3::new(face, STONE, z), Vec3::new(face + deep, STONE + 0.32, z + length));
    s.cuboid(ctx, low, high, PANELS, false);
    s.cuboid(ctx, low + Vec3::new(-0.35, 0.32, -0.35), high + Vec3::new(0.05, 0.14, 0.35), DARK, true);
}

fn south(ctx: &mut Context, s: &mut Scene) {
    // the low brick block along the warehouse and the yard
    s.cuboid(ctx, Vec3::new(WEST - THICK, LOW, 43.0 + THICK), Vec3::new(1.0, 4.0, 48.5), BRICK_WALL, true);
    // the yard's walls, and its roller shutter
    s.cuboid(ctx, Vec3::new(YARD_WEST, LOW, 43.0), Vec3::new(1.0, YARD_ROOF, 43.0 + THICK), BRICK_WALL, true);
}

/// Where the mall meets the street, and how high it and the buildings round its corners are (laser scan: the roof of the
/// hall is 6.0, the ring of stone buildings round it 9.1).
const HALL_ROOF: f32 = 6.0;
const RING_ROOF: f32 = 9.1;
/// Where the stone building's two storeys meet.
const BETWEEN: f32 = 3.9;
/// How far back the stone bay goes: to the mall's north wall.
const BAY_DEEP: f32 = 12.6;
/// The pavilion's two ends, and where along it its doors are.
pub const PAVILION: [(f32, f32); 2] = [(67.7, -21.4), (74.9, -12.4)];
pub const PAVILION_DOORS: [f32; 2] = [4.2, 7.25];

/// The ground the mall and what's round it stands on, from `plan`'s east wall by its north corridor and the pavilion to the south
/// (OpenStreetMap, but for the corridor, which is off the plan on the pavilion's own board).
pub const HALL: [(f32, f32); 18] = [
    (EAST + THICK, -27.7), (67.0, -27.7), (67.7, -21.4), (74.9, -12.4), (84.4, -2.5), (84.0, 1.8), (83.6, 5.8), (75.6, 4.6), (73.8, 12.2),
    (71.8, 11.7), (68.5, 37.2), (69.8, 41.2), (70.9, 45.6), (67.9, 49.4), (66.6, 52.0), (51.1, 44.3), (46.6, 42.5), (EAST + THICK, 37.6),
];
/// Whether a point is inside an outline.
pub fn inside(outline: &[(f32, f32)], at: (f32, f32)) -> bool {
    let mut crossings = 0;
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        if (a.1 > at.1) != (b.1 > at.1) && at.0 < a.0 + (at.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            crossings += 1;
        }
    }
    crossings % 2 == 1
}

fn east(ctx: &mut Context, s: &mut Scene) {
    // the stone bay at the corner of Crown Lane: stone round a curtain wall three floors high, three columns of glass with panels
    // between them and a deep band of panels over the ground floor's
    let g = ground(43.0, -41.0);
    let bay = Frame::north(36.9, -40.3);
    const GLAZED: [f32; 2] = [1.9, 10.1];
    const HEAD: f32 = 7.6;
    const BAND: [f32; 2] = [-1.05, 0.2];
    s.punch(ctx, bay, [0.0, 12.1], [LOW, RING_ROOF], [-0.5, 0.0], STONE_WINDOWS, &[gap(GLAZED, [g - 0.1, HEAD], Fill::Open)]);
    for (k, u) in [[1.9, 4.15], [4.85, 7.15], [7.85, 10.1]].into_iter().enumerate() {
        let mut rows = vec![(5.1, Row::Glass(1)), (3.75, Row::Glass(1)), (2.45, Row::Glass(1)), (1.25, Row::Glass(1)), (BAND[1], Row::Glass(1)), (BAND[0], Row::Panel)];
        if k != 1 {
            rows.extend([(g + 0.3, Row::Glass(1)), (g - 0.1, Row::Panel)]);
        }
        infill(s, ctx, bay, u, HEAD, &rows);
    }
    for u in [[4.15, 4.85], [7.15, 7.85]] {
        s.block(ctx, bay, u, [g - 0.1, HEAD], [-0.3, -0.1], PANELS, true);
        s.block(ctx, bay, u, [g - 0.1, BAND[0]], [-1.3, -0.3], PANELS, true);
    }
    // the door, set back under the band
    s.block(ctx, bay, [4.85, 5.9], [g - 0.1, BAND[0]], [-1.3, -1.2], PANELS, true);
    s.glaze(ctx, bay, [5.9, 7.15], [g - 0.05, BAND[0]], -1.25, 1, true);
    // the landings that show through it, and what's behind them
    for floor in [0.0, PLINTH] {
        s.block(ctx, bay, GLAZED, [floor - 0.22, floor], [-3.6, -0.6], SLAB, true);
        s.block(ctx, bay, GLAZED, [floor, floor + 0.95], [-0.75, -0.72], Skin { outer: INDOORS, inner: INDOORS, edge: FRAME }, false);
    }
    s.block(ctx, bay, [0.0, 12.1], [LOW, RING_ROOF], [-BAY_DEEP, -3.6], Skin { outer: INDOORS, inner: CREAM, edge: ASHLAR }, true);
    for u in [[0.0, 0.5], [11.6, 12.1]] {
        s.block(ctx, bay, u, [LOW, RING_ROOF], [-3.6, -0.5], STONE_WALL, true);
    }
    cap(s, ctx, bay, 12.1, BAY_DEEP);

    // the two-storey stone building with Subway at its corner. On Crown Lane six bays, each a window over a panel, then another
    // window over a panel and louvres; two on the corner, the left one's lower half a glazed door; three on the alley
    let building = [(49.0, -38.3), (70.4, -37.2), (76.4, -29.9), (67.7, -21.4)];
    let middle = (62.0, -29.0);
    const UPPER_GLASS: [f32; 3] = [4.4, 5.55, 7.95];
    const LOWER_GLASS: [f32; 2] = [0.75, 3.15];
    for (k, pair) in building.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let (f, length) = (Frame::between(a, b, middle), Frame::length(a, b));
        let bays: Vec<f32> = match k {
            0 => (0..6).map(|i| length - 1.35 - WIDE - 3.48 * i as f32).collect(),
            1 => vec![1.75, 5.65],
            _ => vec![1.3, 4.9, 8.5],
        };
        let foot = |u: f32| {
            let at = f.at(u + 0.5 * WIDE, 0.0, 0.4);
            ground(at.x, at.z)
        };
        let lower: Vec<Gap> = bays.iter().map(|&u| gap([u, u + WIDE], [foot(u) - 0.1, LOWER_GLASS[1]], Fill::Open)).collect();
        let upper: Vec<Gap> = bays.iter().map(|&u| gap([u, u + WIDE], [UPPER_GLASS[0], UPPER_GLASS[2]], Fill::Open)).collect();
        s.punch(ctx, f, [0.0, length], [LOW, BETWEEN], [-0.5, 0.0], STONE_WINDOWS, &lower);
        s.punch(ctx, f, [0.0, length], [BETWEEN, RING_ROOF], [-0.5, 0.0], STONE_WINDOWS, &upper);
        for gap in &upper {
            infill(s, ctx, f, gap.u, gap.v[1], &[(UPPER_GLASS[1], Row::Glass(2)), (UPPER_GLASS[0], Row::Panel)]);
        }
        for (i, gap) in lower.iter().enumerate() {
            let foot = gap.v[0];
            let rows = match (k, i) {
                (1, 1) => vec![(foot + 2.3, Row::Glass(2)), (foot + 0.05, Row::Glass(2)), (foot, Row::Panel)],
                (0, _) => vec![(2.35, Row::Glass(2)), (LOWER_GLASS[0], Row::Glass(2)), ((foot + 1.0).max(-0.6), Row::Panel), (foot, Row::Louvre)],
                _ => vec![(2.35, Row::Glass(2)), (LOWER_GLASS[0], Row::Glass(2)), (foot, Row::Panel)],
            };
            infill(s, ctx, f, gap.u, gap.v[1], &rows);
        }
    }
    // its back stands up over the hall's roof (laser scan)
    s.slab(ctx, &[(49.0, -38.3), (70.4, -37.2), (76.4, -29.9), (67.7, -21.4), (67.0, -27.7), (49.0, -27.7)], RING_ROOF + 0.22, 0.3, PANELS, stuff::ROOF);
    s.block(ctx, Frame::south(49.0, -27.7), [0.0, 18.0], [HALL_ROOF - 0.4, RING_ROOF], [-0.4, 0.0], STONE_WALL, true);

    // the hall's roof, and the pavilion's front, glass right across: it looks north-east up the alley between the Subway building and
    // the Town Hall (OpenStreetMap), the way the photographs of the square have it
    s.slab(ctx, &HALL, HALL_ROOF, 0.4, ROOFING, stuff::ROOF);
    let middle = (62.0, 10.0);
    let front = Frame::between(PAVILION[0], PAVILION[1], middle);
    let long = Frame::length(PAVILION[0], PAVILION[1]);
    s.block(ctx, front, [0.0, long], [LOW, 0.0], [-0.5, 0.0], PANELS, true);
    s.block(ctx, front, [0.0, long], [5.2, HALL_ROOF + 0.2], [-0.5, 0.0], PANELS, true);
    s.block(ctx, front, [-0.05, long + 0.05], [HALL_ROOF + 0.2, HALL_ROOF + 0.32], [-0.6, 0.14], DARK, false);
    let [from, to] = PAVILION_DOORS;
    for u in [[0.12, 2.5], [8.95, long - 0.12]] {
        for v in [[0.05, 3.0], [3.0, 4.1], [4.1, 5.2]] {
            s.glaze(ctx, front, u, v, -0.17, 1, true);
        }
    }
    for u in [[0.0, 0.12], [2.5, 2.7], [8.75, 8.95], [long - 0.12, long]] {
        s.block(ctx, front, u, [0.0, 5.2], [-0.3, 0.0], PANELS, true);
    }
    s.glaze(ctx, front, [2.7, 8.75], [4.05, 5.2], -0.17, 3, true);
    // the navy board, over the doors and down both sides of them: what's written on it is in signs.rs
    const NAVY_BOARD: Skin = Skin { outer: NAVY_METAL, inner: FRAME, edge: NAVY_METAL };
    s.block(ctx, front, [2.7, 8.75], [2.75, 4.05], [-0.3, 0.05], NAVY_BOARD, true);
    s.block(ctx, front, [2.7, from], [0.0, 2.75], [-0.3, 0.05], NAVY_BOARD, true);
    s.block(ctx, front, [to, 8.75], [0.0, 2.75], [-0.3, 0.05], NAVY_BOARD, true);
    // the doors stand open, their leaves slid back behind the boards' edges
    for u in [[from, from + 0.42], [to - 0.42, to]] {
        s.glaze(ctx, front, u, [0.03, 2.7], -0.4, 1, true);
    }
    s.block(ctx, front, [from, to], [2.6, 2.75], [-0.5, -0.3], DARK, true);
    // the other buildings' walls that show over and beside it
    s.block(ctx, Frame::between((74.9, -12.4), (84.4, -2.5), middle), [0.0, Frame::length((74.9, -12.4), (84.4, -2.5))], [LOW, HALL_ROOF + 0.2], [-0.5, 0.0], PANEL_WALL, true);
    for (a, b) in [((84.4, -2.5), (84.0, 1.8)), ((84.0, 1.8), (83.6, 5.8)), ((83.6, 5.8), (75.6, 4.6))] {
        s.block(ctx, Frame::between(a, b, middle), [0.0, Frame::length(a, b)], [LOW, HALL_ROOF + 0.2], [-0.5, 0.0], PANEL_WALL, true);
    }
}

/// The stone bay's roof edge: one band of metal along the top of the stone, and another that stands out over that.
fn cap(s: &mut Scene, ctx: &mut Context, f: Frame, long: f32, deep: f32) {
    s.block(ctx, f, [-0.08, long + 0.08], [RING_ROOF, RING_ROOF + 0.24], [-deep, 0.08], PANELS, true);
    s.block(ctx, f, [-0.38, long + 0.38], [RING_ROOF + 0.24, RING_ROOF + 0.5], [-deep, 0.38], PANELS, true);
}
