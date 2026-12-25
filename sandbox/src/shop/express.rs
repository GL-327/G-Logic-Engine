//! What's in the Tesco Express at the Esso but its shelves, which `shelving` stands with the Extra's: the counter and its kiosk, the
//! machines to pay at, what's by the window, and who's there. Where it all goes is a guess (see `outside::town::oldswinford::esso`, which has the
//! shop itself). It's always there, as the Extra's is, and the shop round it comes and goes with its square.

use super::front;
use super::goods::{ink, TESCO_BLUE};
use super::inside::{board, counter, machine, panel, printed, WHOLE};
use super::locals::{Does, Part, Place};
use super::outside::fascias::{self, Hand};
use super::outside::scene::Frame;
use super::outside::town::oldswinford::esso;
use super::outside::works::Sketch;
use super::plan::{Department, BAY};
use super::shelving::slab;
use super::signs::{Sign, Signs};
use super::stuff;
use glengine::glam::{Quat, Vec2, Vec3};
use glengine::render::{Material, Surface};
use glengine::{Context, Kit};
use std::sync::Arc;

const fn m(r: f32, g: f32, b: f32, rough: f32, surface: Surface) -> Material {
    Material::new(Vec3::new(r, g, b), rough, 0.0, surface)
}
const WHITE: Material = m(0.78, 0.78, 0.77, 0.5, Surface::Plain);
const BLACK: Material = m(0.02, 0.021, 0.024, 0.35, Surface::Plain);
const GREY: Material = m(0.3, 0.31, 0.33, 0.5, Surface::Plain);
const OAK: Material = m(0.5, 0.34, 0.19, 0.45, Surface::Wood);
const LAMP: Material = m(1.0, 0.93, 0.82, 0.5, Surface::Lamp);
/// The coffee machine's dark red.
const MAROON: Material = m(0.13, 0.008, 0.022, 0.35, Surface::Plain);

const KEY: u64 = 0xE551_0000;
/// How long each of the two lengths of counter is, how deep, and where the first starts: along the shop's front, and in from it.
const COUNTER: [f32; 2] = [2.6, 0.7];
const FROM: (f32, f32) = (-0.25, -6.0);
/// The machines to pay at, along under the window.
const MACHINES: [f32; 3] = [2.65, 4.15, 5.65];

/// Which way something's turned that looks along `out`.
fn towards(out: Vec3) -> Quat {
    Quat::from_rotation_y(out.x.atan2(out.z))
}

pub fn build(ctx: &mut Context, signs: &Signs) {
    for (key, kit, at, turn) in fittings(signs) {
        let boxes: Vec<[Vec3; 2]> = kit.parts.iter().filter(|part| part.high.y - part.low.y > 0.3).map(|part| [part.low, part.high]).collect();
        ctx.spawn_kit(key, &Arc::new(kit), at, turn, &boxes);
    }
}

/// Each thing there is, by what it's shared as, and where it goes.
fn fittings(signs: &Signs) -> Vec<(u64, Kit, Vec3, Quat)> {
    let plot = esso::plot();
    // from the window in, and from the wall behind the counter out
    let (inward, south) = (towards(-plot.out), towards(plot.along));
    let mut all = Vec::new();
    let [long, deep] = COUNTER;
    for k in 0..2 {
        // it's made along z, with whoever's served on its low x side
        all.push((KEY, counter(signs, long, deep, OAK), plot.at(FROM.0, 0.0, FROM.1 - long * k as f32), inward));
        all.push((KEY + 1, by_the_till(), plot.at(FROM.0 - 0.2, 1.1, FROM.1 - long * (k as f32 + 0.8)), south));
    }
    // against the north wall, which isn't quite square with the front
    let north = esso::north();
    for k in 0..3 {
        all.push((KEY + 2, kiosk(signs), north.at(6.5 - 1.45 * k as f32, 0.0, -esso::THICK - 0.31), towards(-north.out)));
    }
    all.extend(MACHINES.map(|u| (KEY + 3, machine(signs), plot.at(u, 0.0, -0.78), inward)));
    all.push((KEY + 4, coffee(), plot.at(7.75, 0.0, -0.72), inward));
    all.push((KEY + 5, hot(), plot.at(9.05, 0.0, -0.68), inward));
    all.push((KEY + 6, lottery(), plot.at(14.0, 0.0, -0.62), inward));
    // these three are the Extra's own
    all.push((0x71B4, front::todays(signs), plot.at(15.8, 0.0, -0.68), inward));
    all.push((0x71B1, front::basket_stacks(), plot.at(0.75, 0.0, -0.62), inward));
    let out = plot.at(4.0, 0.0, 0.62);
    all.push((0x71B2, front::flower_stand(), out.with_y(super::outside::town::lie(Vec2::new(out.x, out.z)) + 0.01), towards(plot.out)));
    all
}

/// Who's in it and on the forecourt.
pub fn place() -> Place {
    let plot = esso::plot();
    let (south, west) = (plot.along, plot.out);
    let part = |does: Does, (u, w): (f32, f32), facing: Vec3| {
        let at = plot.at(u, 0.0, w);
        // out on the forecourt they're on the ground there is
        let y = if w > 0.0 { super::outside::town::lie(Vec2::new(at.x, at.z)) } else { at.y };
        Part { does, at: at.with_y(y), facing }
    };
    let till = FROM.1 - 0.5 * COUNTER[0];
    let parts = vec![
        part(Does::Serves, (-1.42, till), south),
        part(Does::Fills, (9.0, -5.62), -west),
        part(Does::Pays, (0.22, till), -south),
        part(Does::Waits, (1.1, till - 0.2), -south),
        part(Does::Pays, (MACHINES[1] + 0.2, -1.5), west),
        part(Does::Shops, (3.0, -11.1), -west),
        part(Does::Shops, (12.5, -2.9), -west),
        part(Does::Fuels, esso::FILLING, -west),
    ];
    let shelves = esso::rows()
        .into_iter()
        .filter(|row| !matches!(row.department, Department::Stock | Department::Spirits))
        .flat_map(|row| (0..row.bays).map(move |k| (row.from + row.along * BAY * k as f32 + row.facing * (row.depth + 0.45), -row.facing)))
        .collect();
    let corners = [(-4.2, 2.0), (18.0, 2.0), (18.0, -12.5), (-4.2, -12.5)].map(|(u, w)| { let at = plot.at(u, 0.0, w); Vec2::new(at.x, at.z) });
    let out = [(-2.1, -0.55), (-7.5, 4.5), (-13.0, 14.0), (-15.0, 25.6), (-26.0, 26.8), (-44.0, 27.5)].map(|(u, w)| plot.at(u, 0.0, w)).to_vec();
    Place { middle: plot.at(8.0, 0.0, -4.0), low: corners.into_iter().reduce(Vec2::min).unwrap(), high: corners.into_iter().reduce(Vec2::max).unwrap(), floor: esso::FLOOR, parts, shelves, out }
}

/// Draws on a kit as on a wall: x along, y up and z out.
fn draw(kit: &mut Kit, sketch: impl FnOnce(&mut Sketch)) {
    let mut s = Sketch::new(Frame { origin: Vec3::ZERO, along: Vec3::X, out: Vec3::Z });
    sketch(&mut s);
    kit.mesh.append(&s.mesh);
}

/// What's crowded round a till: a card reader on a stalk, a tub of sweets for charity and scratchcards under a clear lid.
fn by_the_till() -> Kit {
    let mut k = Kit::default();
    slab(&mut k.mesh, Vec3::new(-0.03, 0.0, -0.03), Vec3::new(0.03, 0.12, 0.03), GREY);
    slab(&mut k.mesh, Vec3::new(-0.034, 0.2, 0.046), Vec3::new(0.034, 0.25, 0.048), m(0.05, 0.12, 0.2, 0.4, Surface::Lamp));
    panel(&mut k, Vec3::new(-0.045, 0.1, 0.0), Vec3::new(0.045, 0.27, 0.045), BLACK, stuff::PLASTIC);
    for n in 0..6 {
        let (x, colour) = (0.32 + 0.09 * n as f32, [0xE8_2A_8A, 0x2C_9A_D0, 0xF4_D0_3A, 0x3C_A8_4C, 0xE8_50_1E, 0x8A_4A_B8][n]);
        slab(&mut k.mesh, Vec3::new(x, 0.02, -0.12), Vec3::new(x + 0.08, 0.03, 0.12), Material { color: ink(colour) * 0.8, ..WHITE });
    }
    panel(&mut k, Vec3::new(0.3, 0.0, -0.14), Vec3::new(0.88, 0.02, 0.14), GREY, stuff::PLASTIC);
    k
}

/// A length of what's behind the counter: drawers, doors, a lit shelf of packets and a shutter that's drawn over the rest.
fn kiosk(signs: &Signs) -> Kit {
    let mut k = Kit::default();
    let half = 0.72;
    for (y0, y1, deep, face, stuff) in [(0.0, 0.34, 0.4, OAK, stuff::CHIPBOARD), (0.34, 1.02, 0.38, BLACK, stuff::CHIPBOARD), (1.42, 2.1, 0.38, GREY, stuff::SHEET)] {
        panel(&mut k, Vec3::new(-half, y0, -0.3), Vec3::new(half, y1, deep - 0.3), face, stuff);
    }
    board(&mut k.mesh, Vec3::new(0.0, 1.22, 0.004), Vec3::Z, Vec2::new(2.0 * half - 0.04, 0.36), signs.print(Sign::Tobacco), WHOLE, printed(0.3, 0.45));
    for n in 0..8 {
        let y = 1.46 + 0.078 * n as f32;
        slab(&mut k.mesh, Vec3::new(-half + 0.02, y, 0.08), Vec3::new(half - 0.02, y + 0.06, 0.092), Material { color: Vec3::splat(0.42), ..GREY });
    }
    panel(&mut k, Vec3::new(-half, 1.02, -0.3), Vec3::new(half, 1.42, 0.0), WHITE, stuff::CHIPBOARD);
    k
}

/// A coffee machine as tall as whoever's using it, with its cups beside it and a bin under.
fn coffee() -> Kit {
    let mut k = Kit::default();
    draw(&mut k, |s| {
        s.front([-0.34, 0.34], [1.62, 1.9], 0.302, WHITE);
        fascias::centred(s, "COFFEE", [-0.3, 0.3], (1.71, 0.304), 0.12, Hand::Bold, MAROON, 0.0);
        s.front([-0.17, 0.17], [1.16, 1.56], 0.302, m(0.5, 0.22, 0.09, 0.4, Surface::Lamp));
        for n in 0..4 {
            s.front([-0.14, 0.14], [1.2 + 0.085 * n as f32, 1.26 + 0.085 * n as f32], 0.304, m(0.02, 0.008, 0.006, 0.4, Surface::Plain));
        }
        s.front([-0.2, 0.2], [0.78, 1.1], 0.302, BLACK);
        s.boxed([-0.2, 0.2], [0.76, 0.79], [0.3, 0.38], Material::STEEL);
        for (u, tall) in [(-0.29, 0.34), (0.29, 0.26)] {
            s.post((u, 0.34), [0.8, 0.8 + tall], [0.042, 0.045], 10, WHITE);
        }
        s.front([-0.12, 0.12], [0.3, 0.42], 0.302, BLACK);
    });
    panel(&mut k, Vec3::new(-0.36, 0.0, -0.3), Vec3::new(0.36, 1.95, 0.3), MAROON, stuff::SHEET);
    k
}

/// Pies and rolls kept hot behind glass, over a cupboard.
fn hot() -> Kit {
    let mut k = Kit::default();
    draw(&mut k, |s| {
        for v in [0.92, 1.16] {
            s.all_round([-0.4, 0.4], [v, v + 0.012], [-0.24, 0.24], Material::STEEL);
            for n in 0..10 {
                let (u, w) = (-0.33 + 0.165 * (n % 5) as f32, -0.1 + 0.2 * (n / 5) as f32);
                let crust = Material::new(ink([0xC8_89_3A, 0xB0_6A_28, 0xD8_A0_50][n % 3]) * 0.75, 0.8, 0.0, Surface::Plain);
                s.post((u, w), [v + 0.012, v + 0.06], [0.062, 0.05], 10, crust);
            }
        }
        s.under([-0.4, 0.4], 1.398, [-0.2, 0.2], LAMP);
        fascias::centred(s, "HOT FOOD", [-0.4, 0.4], (1.45, 0.282), 0.1, Hand::Bold, WHITE, 0.0);
    });
    panel(&mut k, Vec3::new(-0.45, 1.4, -0.28), Vec3::new(0.45, 1.6, 0.28), Material { color: ink(TESCO_BLUE) * 0.8, ..WHITE }, stuff::SHEET);
    for x in [-0.45, 0.42] {
        panel(&mut k, Vec3::new(x, 0.9, -0.28), Vec3::new(x + 0.03, 1.4, 0.28), GREY, stuff::SHEET);
    }
    panel(&mut k, Vec3::new(-0.45, 0.0, -0.28), Vec3::new(0.45, 0.9, 0.28), GREY, stuff::CHIPBOARD);
    k
}

/// Somewhere to fill in a lottery ticket.
fn lottery() -> Kit {
    let mut k = Kit::default();
    let blue = Material { color: ink(0x1F_4E_9B) * 0.8, ..WHITE };
    draw(&mut k, |s| {
        s.front([-0.32, 0.32], [1.3, 1.52], -0.178, WHITE);
        fascias::centred(s, "LOTTERY", [-0.29, 0.29], (1.36, -0.176), 0.12, Hand::Bold, blue, 0.0);
        for n in 0..4 {
            let u = -0.27 + 0.14 * n as f32;
            s.front([u, u + 0.12], [1.06, 1.24], -0.176, Material { color: ink([0xE8_2A_8A, 0x2C_9A_D0, 0xF4_D0_3A, 0x3C_A8_4C][n]) * 0.8, ..WHITE });
        }
    });
    panel(&mut k, Vec3::new(-0.36, 0.98, -0.22), Vec3::new(0.36, 1.56, -0.18), blue, stuff::CHIPBOARD);
    panel(&mut k, Vec3::new(-0.38, 0.94, -0.24), Vec3::new(0.38, 0.98, 0.24), WHITE, stuff::CHIPBOARD);
    panel(&mut k, Vec3::new(-0.3, 0.0, -0.2), Vec3::new(0.3, 0.94, 0.16), blue, stuff::CHIPBOARD);
    k
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::outside::town::{self, oldswinford::check::{clashes, Walk}};
    use crate::shop::plan::SHELF_TOP;
    use glengine::physics::{Body, Shape};

    fn block(at: Vec3, turn: Quat, low: Vec3, high: Vec3) -> Body {
        Body::new_static(Shape::cuboid((high - low) * 0.5)).with_position(at + turn * ((low + high) * 0.5)).with_rotation(turn)
    }

    /// Every bay of shelves, and every box of the rest of what's stood in the shop.
    fn stood() -> Vec<(String, Body)> {
        let bays = esso::rows().into_iter().enumerate().flat_map(|(r, row)| {
            (0..row.bays).map(move |k| {
                let half = 0.5 * BAY;
                let body = block(row.from + row.along * BAY * k as f32, towards(row.facing), Vec3::new(-half, 0.0, 0.0), Vec3::new(half, SHELF_TOP, row.depth));
                (format!("bay {k} of row {r}, {:?}", row.department), body)
            })
        });
        let kits = fittings(&Signs::blank()).into_iter().enumerate().flat_map(|(n, (key, kit, at, turn))| {
            kit.parts.iter().map(|part| (format!("fitting {n}, {key:x}"), block(at, turn, part.low, part.high))).collect::<Vec<_>>()
        });
        bays.chain(kits).collect()
    }

    /// All there is of the shop and the ground it's on.
    fn built() -> Vec<Body> {
        town::near((10, 15)).solids()
    }

    #[test]
    fn nothing_in_the_shop_stands_in_anything_else() {
        let stood = stood();
        let mut wrong = clashes(&stood, &stood, 0.03);
        let built: Vec<(String, Body)> = built().into_iter().map(|body| (format!("something built at {}", body.position), body)).collect();
        wrong.extend(clashes(&stood, &built, 0.06));
        assert!(wrong.is_empty(), "{} of them: {:#?}", wrong.len(), &wrong[..wrong.len().min(20)]);
    }

    #[test]
    fn every_shelf_and_pump_can_be_walked_to_with_a_floor_all_the_way() {
        let mut solids = built();
        solids.extend(stood().into_iter().map(|(_, body)| body));
        let plot = esso::plot();
        let shop: Vec<Vec2> = esso::dug();
        let inside = |at: Vec2| (0..shop.len()).all(|k| (shop[(k + 1) % shop.len()] - shop[k]).perp_dot(at - shop[k]) * (shop[1] - shop[0]).perp_dot(shop[2] - shop[1]) > 0.0);
        let height = |at: Vec2| if inside(at) { esso::FLOOR } else { town::lie(at) };
        let walk = Walk::new(&solids, (Vec2::new(653.6, 960.5), Vec2::new(694.0, 1010.0)), height, Vec2::new(656.0, 973.0));
        let place = place();
        let mut wanted: Vec<(String, Vec3)> = place.parts.iter().map(|part| (format!("{:?}", part.does), part.at)).collect();
        wanted.extend(place.shelves.iter().enumerate().map(|(k, shelf)| (format!("shelf {k}"), shelf.0)));
        for (name, (u, w)) in [("the store", (21.0, -9.0)), ("the office", (22.6, -2.6)), ("the cash machine", (-3.5, -5.0)), ("the far pump", (12.7, 17.4)), ("the near pump", (7.5, 7.6)), ("the gas", (19.4, 1.4)), ("the air line", (-13.5, 0.2))] {
            wanted.push((name.into(), plot.at(u, 0.0, w)));
        }
        let shut: Vec<&(String, Vec3)> = wanted.iter().filter(|(_, at)| !walk.reaches(*at)).collect();
        assert!(shut.is_empty(), "{} of {} can't be got to: {:#?}", shut.len(), wanted.len(), &shut[..shut.len().min(20)]);
        let holes = walk.holes();
        assert!(holes.is_empty(), "there's nothing underfoot at {} places, {:?} the first", holes.len(), &holes[..holes.len().min(12)]);
    }

    /// The present town's squares come to 490 solid things and 14,400 triangles on average.
    #[test]
    fn its_square_costs_about_what_a_street_does() {
        let (solids, far) = (built().len(), town::far((10, 15)).indices.len() / 3);
        let contents = town::near((10, 15)).contents(Vec3::ZERO);
        let kits: usize = contents.kits.iter().map(|stood| stood.kit.mesh.indices.len()).sum();
        let triangles = (contents.solids.iter().map(|solid| solid.mesh.indices.len()).sum::<usize>() + kits) / 3;
        println!("the Esso's square: {solids} solid things, {triangles} triangles, {} of them kits', and {far} from far off", kits / 3);
        assert!(solids < 900 && triangles < 90_000 && far < 2_500, "{solids} solid things, {triangles} triangles and {far} from far off");
    }

    #[test]
    fn its_a_small_step_up_at_the_door() {
        let door = place().out[0];
        let step = esso::FLOOR - town::lie(Vec2::new(door.x, door.z));
        assert!((0.0..0.09).contains(&step), "{step} m");
    }
}
