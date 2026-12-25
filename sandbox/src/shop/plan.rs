//! Where everything in the shop is, in metres: a full-size copy of the Tesco Extra in Stourbridge's Crown Centre.
//!
//! x runs east, z south and y up from the sales floor, which is 79.2 m above the sea. The whole is turned 4.88 degrees so the
//! building's long walls lie along the axes. The outline and the streets are OpenStreetMap's; roofs and ground are the
//! Environment Agency's 1 m laser scan; window and floor heights are measured off the architect's photographs against those two.
//! Doors, tills, travelators, the lift and the mezzanine are where the AccessAble survey walks past them. What stands in which
//! aisle isn't published anywhere: that part, and every size marked so, is typical of a Tesco Extra and an estimate.

use glengine::glam::{Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;

/// The mezzanine's floor. The windows round the clothes there start just above it (3.8 to 4.3 off the photographs).
pub const MEZZANINE: f32 = 3.9;
/// The two floors of car park underneath: 48 steps of 180 mm down to the lower one (AccessAble).
pub const CAR_PARK: [f32; 2] = [-4.32, -8.64];
/// Roof: a shallow pitch from the east and west walls up to a ridge running north to south (laser scan).
pub const EAVES: f32 = 8.65;
pub const RIDGE: f32 = 9.7;
pub const RIDGE_X: f32 = 2.0;
/// The ceiling under the mezzanine: white ribbed deck (survey's photographs 10, 11 and 14; how high is an estimate).
pub const LOW_CEILING: f32 = 3.35;
/// Over the open sales floor and the clothes there's no ceiling, only the roof's own ribbed deck on steel trusses, with short
/// lamps hung under it in rows (photographs 13, 15 and 16, and the clothes' second). How high the trusses' feet and the lamps are is
/// an estimate, from how the lamps draw together down an aisle.
pub const TRUSS: f32 = 7.35;
pub const LAMPS: f32 = 6.9;

/// The underside of the roof at an x.
pub fn deck(x: f32) -> f32 {
    super::outside::walls::roof_height(x) - 0.3
}

/// Inside faces of the sales floor's walls: west, east, north, and south as far east as `YARD_EAST`, beyond which it runs on to
/// `SOUTH`. What's south of `BACK_WALL` and west of `YARD_EAST` is the warehouse and the lorry yard.
pub const WEST: f32 = -35.4;
pub const EAST: f32 = 36.6;
pub const NORTH: f32 = -38.0;
pub const BACK_WALL: f32 = 18.0;
pub const YARD_EAST: f32 = 7.0;
pub const SOUTH: f32 = 42.2;
/// Where the lorries stand, roofed over at 4.6 m, between the warehouse and the wing (laser scan).
pub const YARD_WEST: f32 = -18.5;
pub const YARD_ROOF: f32 = 4.6;

/// The staff doors in the back wall, between the milk and the meat, how wide they are and how thick the wall is; and the store room behind
/// it, its lowest and highest x and z.
pub const STAFF_DOORS: Vec3 = Vec3::new(-9.4, 0.0, BACK_WALL);
pub const STAFF_WIDTH: f32 = 1.5;
pub const WALL: f32 = 0.45;
pub const STORE: (Vec2, Vec2) = (Vec2::new(-18.3, BACK_WALL + WALL), Vec2::new(YARD_EAST - WALL, 29.0));
/// The chest freezer, the wheelie bin, the cleaners' cupboard and the covered cage (see `hides`): where each stands and which way it faces.
pub const HIDES: [(Vec3, Vec3); 4] = [
    (Vec3::new(YARD_EAST + 0.5, 0.0, 26.0), Vec3::X),
    (Vec3::new(4.6, 0.0, 28.3), Vec3::NEG_Z),
    (Vec3::new(EAST - 0.54, 0.0, 13.2), Vec3::NEG_X),
    (Vec3::new(1.4, 0.0, 28.4), Vec3::NEG_Z),
];

/// The mezzanine covers the north-west: `WEST` to this far east, `NORTH` to this far south.
pub const MEZZANINE_EAST: f32 = 5.0;
pub const MEZZANINE_SOUTH: f32 = -8.0;

/// The way in from the mall and the way out to it, both in the east wall: their middles, 2.2 m wide (AccessAble). The way in's at the
/// end of the passage behind the cafe, where photograph 18 sees it past the lifts; how far the way out is from it is a guess.
pub const WAY_IN: Vec3 = Vec3::new(36.8, 0.0, -24.9);
pub const WAY_OUT: Vec3 = Vec3::new(36.8, 0.0, -18.6);
pub const DOOR_WIDTH: f32 = 2.2;
pub const DOOR_HEIGHT: f32 = 2.4;

/// The travelators up to the mezzanine climb west along the north wall at 12 degrees, past windows that step up with them.
pub const TRAVELATOR_FOOT: f32 = 26.2;
pub const TRAVELATOR_HEAD: f32 = TRAVELATOR_FOOT - MEZZANINE / 0.21256;
/// The middles of the two, up then down, and how wide each one's pallets are.
pub const TRAVELATORS: [f32; 2] = [-36.6, -34.8];
pub const TRAVELATOR_WIDTH: f32 = 1.0;
/// Those down to the car park start in the mall, to the left of the shop's doors as you face them, and fall south beside a stair.
pub const DOWN_TRAVELATORS: [f32; 2] = [39.25, 40.95];
pub const STAIR: [f32; 2] = [41.75, 43.1];

/// The customer lift, 35 m from the way in at the far right corner, a metre from the clothes above.
pub const LIFT: Vec3 = Vec3::new(3.2, 0.0, -36.6);

/// Shelving is in bays this wide (a 1.25 m bay is the UK's usual), back to back in runs along x.
pub const BAY: f32 = 1.25;
/// Half the depth of a run, back to back, and the pitch from one run to the next: aisles 2.35 m across (estimates; the survey found
/// most over 1.5 m).
pub const RUN_HALF: f32 = 0.55;
pub const RUN_PITCH: f32 = 3.45;
pub const SHELF_TOP: f32 = 2.05;
/// Freezers are chests with a cabinet over them (photographs 12 and 13), and stand out further than shelving (an estimate).
pub const FREEZER_DEPTH: f32 = 0.82;
pub const PROMOTION_DEPTH: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Department {
    Produce,
    Bakery,
    Dairy,
    Meat,
    ReadyMeals,
    Frozen,
    Tins,
    Pasta,
    Cereal,
    Tea,
    Biscuits,
    Crisps,
    Sweets,
    Drinks,
    Beer,
    Wine,
    Spirits,
    Cleaning,
    Laundry,
    Paper,
    Health,
    Beauty,
    Baby,
    Pets,
    Home,
    Electrical,
    Toys,
    Stationery,
    Christmas,
    Garden,
    /// Loose, in the bakery's baskets.
    Loaves,
    /// What's kept in its boxes over the top shelves.
    Stock,
}

impl Department {
    /// What the sign over the aisle says.
    pub fn sign(self) -> &'static str {
        match self {
            Department::Produce => "Fruit & Vegetables",
            Department::Bakery | Department::Loaves => "Bakery",
            Department::Dairy => "Milk, Butter & Eggs",
            Department::Meat => "Fresh Meat & Fish",
            Department::ReadyMeals => "Ready Meals & Pizza",
            Department::Frozen => "Frozen Food",
            Department::Tins => "Tinned Food & Soup",
            Department::Pasta => "Pasta, Rice & World Foods",
            Department::Cereal => "Breakfast Cereals",
            Department::Tea => "Tea, Coffee & Sugar",
            Department::Biscuits => "Biscuits & Cakes",
            Department::Crisps => "Crisps & Snacks",
            Department::Sweets => "Chocolate & Sweets",
            Department::Drinks => "Soft Drinks & Water",
            Department::Beer => "Beer & Cider",
            Department::Wine => "Wine",
            Department::Spirits => "Spirits",
            Department::Cleaning => "Household Cleaning",
            Department::Laundry => "Laundry",
            Department::Paper => "Toilet Roll & Kitchen Roll",
            Department::Health => "Health & Medicines",
            Department::Beauty => "Hair & Beauty",
            Department::Baby => "Baby & Toddler",
            Department::Pets => "Pet Food & Care",
            Department::Home => "Cookshop & Home",
            Department::Electrical => "Electrical & Phones",
            Department::Toys => "Toys & Games",
            Department::Stationery => "Cards, Books & News",
            Department::Christmas => "Christmas",
            Department::Garden => "DIY, Car & Garden",
            Department::Stock => "",
        }
    }
}

/// What holds the goods: open shelving, a chiller cabinet open or a freezer with doors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fitting {
    Shelves,
    Chiller,
    Freezer,
    /// The end of a run: a yellow frame with a few things on offer in it, piled up, and what's off them on a board over the top.
    Promotion,
}

/// A row of bays all facing one way, from `from` along x (or z, for one against the east or west wall).
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// The middle of the back of its first bay, on the floor.
    pub from: Vec3,
    /// The way the row runs, and the way its bays face.
    pub along: Vec3,
    pub facing: Vec3,
    pub bays: usize,
    /// How far it comes out from its back.
    pub depth: f32,
    pub fitting: Fitting,
    pub department: Department,
}

/// First and last x of the two blocks of long runs, with a cross aisle between, and of the short ones in the wing.
pub const FRONT_BLOCK: [f32; 2] = [-5.25, 21.0];
pub const REAR_BLOCK: [f32; 2] = [-30.25, -9.0];
pub const WING_BLOCK: [f32; 2] = [9.0, 20.25];
/// Runs in the long blocks, counted from the north; the first four stand in the rear block only, behind the fruit and vegetables.
const LONG_RUNS: usize = 15;
const REAR_ONLY: usize = 4;
const FIRST_RUN: f32 = -34.4;
const WING_RUNS: usize = 6;
const FIRST_WING_RUN: f32 = 21.6;

pub fn long_run_z(k: usize) -> f32 {
    FIRST_RUN + RUN_PITCH * k as f32
}

pub fn wing_run_z(k: usize) -> f32 {
    FIRST_WING_RUN + RUN_PITCH * k as f32
}

/// Every row of bays on the sales floor.
pub fn rows() -> Vec<Row> {
    use Department::*;
    // each run's north and south faces, front block then rear. The two faces across an aisle belong together
    const REAR_FIRST: [[Department; 2]; REAR_ONLY] = [[Health, Health], [Beauty, Beauty], [Beauty, Baby], [Baby, Pets]];
    const FACES: [[Department; 4]; LONG_RUNS - REAR_ONLY] = [
        [Produce, Bakery, Pets, Cleaning],
        [Bakery, Biscuits, Cleaning, Laundry],
        [Biscuits, Crisps, Laundry, Paper],
        [Crisps, Sweets, Paper, Tea],
        [Sweets, Cereal, Tea, Pasta],
        [Cereal, Tins, Pasta, Tins],
        [Tins, Drinks, Tins, Drinks],
        [Drinks, Frozen, Drinks, Frozen],
        [Frozen, Frozen, Frozen, Frozen],
        [Frozen, ReadyMeals, Frozen, Meat],
        [ReadyMeals, Dairy, Meat, Dairy],
    ];
    const WING: [[Department; 2]; WING_RUNS] = [[Christmas, Christmas], [Toys, Stationery], [Stationery, Electrical], [Home, Garden], [Beer, Beer], [Wine, Spirits]];
    let mut rows = Vec::new();
    let mut run = |z: f32, block: [f32; 2], faces: [Department; 2]| {
        for (facing, department) in [Vec3::NEG_Z, Vec3::Z].into_iter().zip(faces) {
            let fitting = match department {
                Dairy | Meat | ReadyMeals => Fitting::Chiller,
                Frozen => Fitting::Freezer,
                _ => Fitting::Shelves,
            };
            let bays = ((block[1] - block[0]) / BAY).round() as usize;
            rows.push(Row { from: Vec3::new(block[0] + 0.5 * BAY, 0.0, z), along: Vec3::X, facing, bays, depth: if fitting == Fitting::Freezer { FREEZER_DEPTH } else { RUN_HALF }, fitting, department });
        }
    };
    for (k, faces) in REAR_FIRST.into_iter().enumerate() {
        run(long_run_z(k), REAR_BLOCK, faces);
    }
    for (k, faces) in FACES.into_iter().enumerate() {
        let z = long_run_z(k + REAR_ONLY);
        run(z, FRONT_BLOCK, [faces[0], faces[1]]);
        run(z, REAR_BLOCK, [faces[2], faces[3]]);
    }
    for (k, faces) in WING.into_iter().enumerate() {
        run(wing_run_z(k), WING_BLOCK, faces);
    }
    // what's on offer stands across the ends of the runs (photographs 6, 9 and 11), a bay wide
    const OFFERS: [Department; 14] = [Crisps, Drinks, Sweets, Beer, Biscuits, Laundry, Cereal, Christmas, Drinks, Tea, Paper, Crisps, Wine, Cleaning];
    let mut offer = OFFERS.into_iter().cycle();
    let mut end = |x: f32, z: f32, facing: Vec3| rows.push(Row { from: Vec3::new(x, 0.0, z), along: Vec3::Z, facing, bays: 1, depth: PROMOTION_DEPTH, fitting: Fitting::Promotion, department: offer.next().unwrap() });
    for k in 0..LONG_RUNS {
        if k >= REAR_ONLY {
            end(FRONT_BLOCK[1], long_run_z(k), Vec3::X);
            end(FRONT_BLOCK[0], long_run_z(k), Vec3::NEG_X);
        }
        end(REAR_BLOCK[1], long_run_z(k), Vec3::X);
    }
    for k in 0..WING_RUNS {
        end(WING_BLOCK[1], wing_run_z(k), Vec3::X);
    }
    // and in pairs, back to back, on the open floor inside the doors (the survey's photographs of the entrance have them)
    for (x, z) in [(29.6, -23.6), (24.6, -26.6), (24.6, -22.6), (30.2, -9.6)] {
        for facing in [Vec3::X, Vec3::NEG_X] {
            end(x, z, facing);
        }
    }
    let mut wall = |from: Vec3, along: Vec3, facing: Vec3, bays: usize, depth: f32, fitting: Fitting, department: Department| rows.push(Row { from, along, facing, bays, depth, fitting, department });
    // against the back wall, milk and meat nearest the cold rooms behind it
    wall(Vec3::new(-29.6, 0.0, BACK_WALL), Vec3::X, Vec3::NEG_Z, 16, 0.85, Fitting::Chiller, Dairy);
    wall(Vec3::new(-8.0, 0.0, BACK_WALL), Vec3::X, Vec3::NEG_Z, 11, 0.85, Fitting::Chiller, Meat);
    // along the west wall
    wall(Vec3::new(WEST, 0.0, -31.0), Vec3::Z, Vec3::X, 18, 0.6, Fitting::Shelves, Health);
    wall(Vec3::new(WEST, 0.0, -7.4), Vec3::Z, Vec3::X, 17, 0.6, Fitting::Shelves, Drinks);
    // the wing's south and west walls
    wall(Vec3::new(9.6, 0.0, SOUTH), Vec3::X, Vec3::NEG_Z, 12, 0.6, Fitting::Shelves, Wine);
    // fruit and vegetables: chilled along the foot of the mezzanine's north wall
    wall(Vec3::new(-8.4, 0.0, NORTH), Vec3::X, Vec3::Z, 8, 0.85, Fitting::Chiller, Produce);
    rows
}

/// Racking in the store room, which nobody shops at.
pub fn store_rows() -> Vec<Row> {
    let row = |from: Vec3, along: Vec3, facing: Vec3, bays: usize| Row { from, along, facing, bays, depth: 0.6, fitting: Fitting::Shelves, department: Department::Stock };
    vec![row(Vec3::new(STORE.0.x, 0.0, 20.4), Vec3::Z, Vec3::X, 6), row(Vec3::new(-16.6, 0.0, STORE.1.y), Vec3::X, Vec3::NEG_Z, 11)]
}

/// The bakery: where its staff stand, between the counter and the ovens, under the side of the travelators (that there's one is found; where,
/// a guess).
pub const BAKERY: Vec3 = Vec3::new(12.4, 0.0, -32.55);

/// Islands of sloping crates for fruit and vegetables: the middle of each on the floor, and half its size.
pub fn produce_tables() -> Vec<(Vec3, Vec2)> {
    let mut tables = Vec::new();
    for column in 0..4 {
        for row in 0..2 {
            tables.push((Vec3::new(-1.2 + 5.4 * column as f32, 0.0, -27.9 + 3.8 * row as f32), Vec2::new(1.9, 0.95)));
        }
    }
    tables
}

/// Things on offer stacked on pallets in the way of whoever comes in, and along the front of the aisles: where the middle of each is on
/// the floor, which way it's turned and what's on it. The survey's photographs of the entrance have some; which, a guess.
pub const PALLETS: [(Vec3, f32, Department); 8] = [
    (Vec3::new(33.4, 0.0, -22.6), 0.0, Department::Drinks),
    (Vec3::new(28.0, 0.0, -27.2), 0.0, Department::Paper),
    (Vec3::new(27.4, 0.0, -21.6), 0.0, Department::Beer),
    (Vec3::new(21.4, 0.0, -25.4), FRAC_PI_2, Department::Christmas),
    (Vec3::new(24.3, 0.0, -17.15), FRAC_PI_2, Department::Beer),
    (Vec3::new(24.3, 0.0, -10.25), FRAC_PI_2, Department::Drinks),
    (Vec3::new(24.3, 0.0, -3.35), FRAC_PI_2, Department::Paper),
    (Vec3::new(23.4, 0.0, 28.5), FRAC_PI_2, Department::Christmas),
];
pub const PALLET: Vec2 = Vec2::new(1.2, 1.0);

/// How far off a row somebody stands to take something from it.
pub const STAND_OFF: f32 = 0.66;

/// The staffed tills: sixteen of them (the survey names till 16), each lane running east, 2.2 m apart.
pub const TILLS: usize = 16;
pub const TILL_X: [f32; 2] = [26.2, 30.0];
pub fn till_z(k: usize) -> f32 {
    6.2 + 2.2 * k as f32
}

/// Self-service: two rows of machines facing each other either side of a pen by the way out.
pub fn self_checkouts() -> Vec<(Vec3, Vec3)> {
    (0..12).map(|k| (Vec3::new(26.6 + 1.35 * (k % 6) as f32, 0.0, if k < 6 { -4.4 } else { 2.6 }), if k < 6 { Vec3::Z } else { Vec3::NEG_Z })).collect()
}

/// Customer services, travel money and the tobacco kiosk, one counter along the front to the right of the way in: from, to, depth.
pub const DESK: [Vec3; 2] = [Vec3::new(33.2, 0.0, -37.4), Vec3::new(33.2, 0.0, -29.4)];
pub const DESK_DEPTH: f32 = 0.8;
/// The corner of handsets for scanning as you shop, by the way in.
pub const HANDSETS: Vec3 = Vec3::new(27.2, 0.0, -16.6);
/// Where trolleys wait, just outside the way in on its right.
pub const TROLLEYS: Vec3 = Vec3::new(38.7, 0.0, -27.3);
/// The shops let into the front of this one: the cobbler's, open to the mall, and the optician's, open to the front of the shop. Their
/// lowest and highest x and z. That they're there is found (survey); where along it each is, a guess.
pub const COBBLER: (Vec2, Vec2) = (Vec2::new(33.2, 17.6), Vec2::new(36.6, 24.0));
pub const OPTICIAN: (Vec2, Vec2) = (Vec2::new(32.7, -14.6), Vec2::new(36.6, -7.6));

/// Steel columns holding up the mezzanine and the roof, every 7.3 m or so along the runs (estimate; the photographs show them
/// standing in the shelving).
pub fn columns() -> Vec<Vec2> {
    let mut at = Vec::new();
    for x in [-34.9, -28.4, -20.9, -13.4, -7.1, 0.4, 7.9, 15.4, 22.9, 30.4] {
        for k in [0usize, 2, 4, 6, 8, 10, 12, 14] {
            let z = long_run_z(k);
            if !(x > 6.0 && k < 2) {
                at.push(Vec2::new(x, z));
            }
        }
    }
    at
}

/// A solid thing people walk round, seen from above: its lowest and highest x and z.
#[cfg(test)]
pub type Footprint = (Vec2, Vec2);

/// Everything on the sales floor that people walk round.
#[cfg(test)]
pub fn footprints() -> Vec<Footprint> {
    let mut prints: Vec<Footprint> = Vec::new();
    let mut add = |a: Vec3, b: Vec3| prints.push((Vec2::new(a.x.min(b.x), a.z.min(b.z)), Vec2::new(a.x.max(b.x), a.z.max(b.z))));
    for row in rows() {
        let start = row.from - row.along * 0.5 * BAY;
        add(start, start + row.along * BAY * row.bays as f32 + row.facing * row.depth);
    }
    for (at, half) in produce_tables() {
        add(at - Vec3::new(half.x, 0.0, half.y), at + Vec3::new(half.x, 0.0, half.y));
    }
    // the freezer and the cupboard, a little bigger than they are
    for (at, half) in [(HIDES[0].0, Vec3::new(0.42, 0.0, 0.88)), (HIDES[2].0, Vec3::new(0.52, 0.0, 0.64))] {
        add(at - half, at + half);
    }
    for (at, turn, _) in PALLETS {
        let half = if turn == 0.0 { PALLET } else { Vec2::new(PALLET.y, PALLET.x) } * 0.5;
        add(at - Vec3::new(half.x, 0.0, half.y), at + Vec3::new(half.x, 0.0, half.y));
    }
    for k in 0..TILLS {
        add(Vec3::new(TILL_X[0], 0.0, till_z(k) - 0.45), Vec3::new(TILL_X[1], 0.0, till_z(k) + 0.45));
    }
    for (at, _) in self_checkouts() {
        add(at - Vec3::new(0.6, 0.0, 0.4), at + Vec3::new(0.6, 0.0, 0.4));
    }
    add(DESK[0], DESK[1] + Vec3::X * DESK_DEPTH);
    add(HANDSETS + Vec3::new(-0.1, 0.0, -2.2), HANDSETS + Vec3::new(0.1, 0.0, -0.1));
    add(HANDSETS + Vec3::new(0.0, 0.0, -0.09), HANDSETS + Vec3::new(2.2, 0.0, 0.1));
    for shop in [COBBLER, OPTICIAN] {
        prints.push(shop);
    }
    let mut add = |a: Vec3, b: Vec3| prints.push((Vec2::new(a.x.min(b.x), a.z.min(b.z)), Vec2::new(a.x.max(b.x), a.z.max(b.z))));
    // the travelators and what's shut off under them
    add(Vec3::new(TRAVELATOR_HEAD, 0.0, NORTH), Vec3::new(TRAVELATOR_FOOT, 0.0, TRAVELATORS[1] + 0.9));
    add(LIFT - Vec3::new(1.4, 0.0, 1.4), LIFT + Vec3::new(1.4, 0.0, 1.4));
    for c in columns() {
        add(Vec3::new(c.x - 0.15, 0.0, c.y - 0.15), Vec3::new(c.x + 0.15, 0.0, c.y + 0.15));
    }
    prints
}

/// Whether a point is on the sales floor, inside its walls.
#[cfg(test)]
pub fn on_sales_floor(at: Vec2) -> bool {
    at.x > WEST && at.x < EAST && at.y > NORTH && (at.y < BACK_WALL || (at.x > YARD_EAST && at.y < SOUTH))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: Footprint, b: Footprint) -> f32 {
        (a.1.min(b.1) - a.0.max(b.0)).min_element()
    }

    #[test]
    fn nothing_on_the_sales_floor_stands_in_anything_else_or_through_a_wall() {
        let prints = footprints();
        // the last of them are the columns, which stand in the shelving on purpose
        let solid = &prints[..prints.len() - columns().len()];
        for (i, &a) in solid.iter().enumerate() {
            for &b in &solid[i + 1..] {
                assert!(overlap(a, b) < 0.01, "{a:?} and {b:?} overlap");
            }
            for corner in [a.0 + 0.02, a.1 - 0.02, Vec2::new(a.0.x + 0.02, a.1.y - 0.02), Vec2::new(a.1.x - 0.02, a.0.y + 0.02)] {
                assert!(on_sales_floor(corner), "{a:?} is through a wall at {corner}");
            }
        }
    }

    #[test]
    fn a_trolley_gets_from_the_way_in_to_every_row_and_out_past_the_tills() {
        // a half-metre grid flooded from the way in, with everything grown by half a trolley's width
        const STEP: f32 = 0.25;
        const HALF_TROLLEY: f32 = 0.35;
        let (low, high) = (Vec2::new(WEST, NORTH), Vec2::new(EAST, SOUTH));
        let (w, h) = (((high.x - low.x) / STEP) as usize, ((high.y - low.y) / STEP) as usize);
        let at = |i: usize, j: usize| low + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * STEP;
        let prints = footprints();
        let free = |p: Vec2| on_sales_floor(p) && !prints.iter().any(|f| p.cmpgt(f.0 - HALF_TROLLEY).all() && p.cmplt(f.1 + HALF_TROLLEY).all());
        let cell = |p: Vec2| (((p.x - low.x) / STEP) as usize, ((p.y - low.y) / STEP) as usize);
        let mut seen = vec![false; w * h];
        let first = cell(Vec2::new(WAY_IN.x - 1.0, WAY_IN.z));
        let mut queue = vec![first];
        seen[first.1 * w + first.0] = true;
        while let Some((i, j)) = queue.pop() {
            for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (i as i32 + di, j as i32 + dj);
                if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 || seen[b as usize * w + a as usize] || !free(at(a as usize, b as usize)) {
                    continue;
                }
                seen[b as usize * w + a as usize] = true;
                queue.push((a as usize, b as usize));
            }
        }
        for row in rows() {
            let middle = row.from + row.along * BAY * 0.5 * (row.bays as f32 - 1.0) + row.facing * (row.depth + STAND_OFF);
            let (i, j) = cell(Vec2::new(middle.x, middle.z));
            assert!(seen[j * w + i], "no way to the {:?} at {middle}", row.department);
        }
        for beyond in [Vec2::new(WAY_OUT.x - 1.0, WAY_OUT.z), Vec2::new(32.0, till_z(TILLS - 1)), Vec2::new(LIFT.x, LIFT.z + 2.0)] {
            let (i, j) = cell(beyond);
            assert!(seen[j * w + i], "no way to {beyond}");
        }
    }
}
