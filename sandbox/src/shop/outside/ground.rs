//! How high the ground is: the Environment Agency's 1 m laser scan with the buildings and trees taken out, read every 4 m, in
//! centimetres above the sales floor (see `plan`), from Tesco Extra and the top of the ring road to past Oldswinford. Under the shop
//! it's the car park's digging, which this isn't used for.
//!
//! The High Street and the shop's own ground were built on an earlier reading of the same scan, and stay on that. It was right to a few
//! centimetres there and up to 11 m out further east, where the scan's server had cut it short.

/// The west edge, the north edge and the spacing of the table, m.
const X0: f32 = -260.0;
const Z0: f32 = -476.0;
const STEP: f32 = 4.0;
const COLUMNS: usize = 281;
const ROWS: usize = 433;
/// Rows from the north, each from the west, two bytes a height with the low one first.
static TABLE: &[u8; 2 * COLUMNS * ROWS] = include_bytes!("heights.bin");

fn at(i: usize, j: usize) -> f32 {
    let k = 2 * (j * COLUMNS + i);
    i16::from_le_bytes([TABLE[k], TABLE[k + 1]]) as f32 * 0.01
}

/// The ground's height at a point, m, blended between the four nearest table points and held at the table's edge.
pub fn height(x: f32, z: f32) -> f32 {
    let fx = ((x - X0) / STEP).clamp(0.0, (COLUMNS - 1) as f32 - 1e-3);
    let fz = ((z - Z0) / STEP).clamp(0.0, (ROWS - 1) as f32 - 1e-3);
    let (i, j) = (fx as usize, fz as usize);
    let (a, b) = (fx - i as f32, fz - j as f32);
    let north = at(i, j) * (1.0 - a) + at(i + 1, j) * a;
    let south = at(i, j + 1) * (1.0 - a) + at(i + 1, j + 1) * a;
    north * (1.0 - b) + south * b
}

/// What's stood on is cut along the lines of a lattice this wide, every node of it one of the laser table's. The streets in
/// `streets_data` are the `NODES` of it from `FIRST` on, and it goes on past them all ways.
pub const CELL: f32 = 8.0;
pub const FIRST: (f32, f32) = (-80.0, -144.0);
pub const NODES: (usize, usize) = (61, 53);

/// The mall's floor is at 0 and its outline is `walls::HALL`: the ground inside it is held just under that.
fn node(i: i32, j: i32) -> f32 {
    let (x, z) = (FIRST.0 + CELL * i as f32, FIRST.1 + CELL * j as f32);
    if super::walls::inside(&super::walls::HALL, (x, z)) { -0.12 } else { height(x, z) }
}

/// The lie of the land at a point: blended between the four nearest nodes of the lattice, which is how the pieces of it that are
/// stood on are cut. Pavements are at it, and carriageways a kerb's height under it.
pub fn surface(x: f32, z: f32) -> f32 {
    let (fx, fz) = ((x - FIRST.0) / CELL, (z - FIRST.1) / CELL);
    let (i, j) = (fx.floor() as i32, fz.floor() as i32);
    let (a, b) = (fx - i as f32, fz - j as f32);
    let north = node(i, j) * (1.0 - a) + node(i + 1, j) * a;
    let south = node(i, j + 1) * (1.0 - a) + node(i + 1, j + 1) * a;
    north * (1.0 - b) + south * b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_high_street_lies_where_it_was_first_built() {
        // down the middle of it from the clock to the ring road, as the first reading had it
        const WAS: [(f32, f32, f32); 10] = [
            (117.0, -14.2, -0.439), (146.4, 9.9, 0.260), (175.0, 34.9, 0.737), (202.6, 61.0, 1.140), (229.1, 88.2, 1.508),
            (254.0, 117.0, 1.880), (279.7, 144.9, 2.264), (306.6, 171.7, 2.751), (335.2, 196.7, 3.191), (349.7, 208.9, 3.310),
        ];
        for (x, z, was) in WAS {
            assert!((height(x, z) - was).abs() < 0.02, "({x}, {z}) is at {} and was at {was}", height(x, z));
        }
    }
}
