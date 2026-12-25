//! The town past the High Street: the ring road all the way round, and Hagley Road out to Oldswinford. It's in squares of `SIDE`, each
//! made by a function of nothing but the tables here and which one it is, so that any thread can make any of them in any order and get
//! the same. `TOWN.md` says what each part's made from, and what of it is a guess.

mod cut;
mod ground;
mod houses;
mod houses_data;
mod marks;
mod net;
pub mod oldswinford;
pub mod open;
mod plots;
mod roads_data;
mod stood;
pub mod trees;
mod under;

use super::works::Works;
use glengine::glam::Vec2;
use glengine::render::MeshData;
pub use ground::lie;
#[cfg(test)]
pub use houses::{all as buildings, raise};
pub use houses::KNOWN;

/// How big a square is, m. The first runs from the middle of the sales floor to the south and east.
pub const SIDE: f32 = 64.0;
/// The first and last squares there are, east and south.
const FROM: (i32, i32) = (-4, -8);
const TO: (i32, i32) = (13, 19);

/// Whether it's there: always, but for `GLENGINE_SQUARES=0`, to see what the streets round the shop cost without it, or with more of
/// those side by side (see `towns`), which would be in its way.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("GLENGINE_SQUARES").as_deref() != Ok("0") && super::towns().len() == 1)
}

/// Down the pavement on the east of Hagley Road from the ring road to the Esso and back up the other: the middle of the way, x and z, and
/// how far there's pavement either side of it, as whoever walks there has it.
pub fn hagley_road() -> Vec<(f32, f32, f32)> {
    const EACH: f32 = 9.0;
    const DOWN: [(f32, f32); 12] = [
        (396.5, 312.0), (410.0, 400.0), (424.0, 470.0), (462.0, 575.0), (478.0, 605.0), (532.0, 694.0), (549.0, 712.0), (598.0, 800.0), (626.0, 872.0), (636.0, 915.0), (642.0, 945.0), (645.0, 957.0),
    ];
    let mut middles: Vec<(Vec2, f32)> = Vec::new();
    for two in DOWN.windows(2) {
        let (a, b) = (Vec2::from(two[0]), Vec2::from(two[1]));
        let count = (a.distance(b) / EACH).round().max(1.0) as usize;
        for k in 0..count {
            middles.extend(net::net().middle_of_road(a.lerp(b, k as f32 / count as f32)));
        }
    }
    // the road's sampled in even steps, but it bends, and one that comes hard on the last is no step at all
    middles.dedup_by(|b, a| a.0.distance(b.0) < 0.55 * EACH);
    let beside = |k: usize, side: f32| {
        let (from, to) = (middles[k.saturating_sub(1)].0, middles[(k + 1).min(middles.len() - 1)].0);
        let way = (to - from).normalize();
        let (at, half) = middles[k];
        let margin = net::margin(net::Class::Main);
        let at = at + Vec2::new(way.y, -way.x) * side * (half + 0.5 * margin);
        (at.x, at.y, 0.5 * margin)
    };
    (0..middles.len()).map(|k| beside(k, 1.0)).chain((0..middles.len()).rev().map(|k| beside(k, -1.0))).collect()
}

/// Whether a place is in one of the squares.
pub fn covers(x: f32, z: f32) -> bool {
    let (i, j) = ((x / SIDE).floor() as i32, (z / SIDE).floor() as i32);
    (FROM.0..=TO.0).contains(&i) && (FROM.1..=TO.1).contains(&j)
}

/// Every square there's any of the town in.
pub fn squares() -> impl Iterator<Item = (i32, i32)> {
    (FROM.1..=TO.1).flat_map(|j| (FROM.0..=TO.0).map(move |i| (i, j)))
}

/// Everything in a square that's to be walked on, into and broken. It's the same whenever it's asked for, and asks nothing of the game.
pub fn near(square: (i32, i32)) -> Works {
    let mut works = Works::default();
    let mut dug = under::dug();
    dug.extend(oldswinford::dug());
    ground::lay(&mut works, square, &dug);
    under::build(&mut works, square);
    stood::build(&mut works, square);
    houses::build(&mut works, square);
    works
}

/// The same as it's seen from far off, as few triangles as will do.
pub fn far(square: (i32, i32)) -> MeshData {
    let mut far = ground::from_afar(square);
    under::from_afar(&mut far, square);
    stood::from_afar(&mut far, square);
    houses::from_afar(&mut far, square);
    far
}
