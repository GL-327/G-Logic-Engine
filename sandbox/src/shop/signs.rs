//! Everything written up round the shop: over the aisles, on the walls, on screens.

use super::goods::{ink, tesco, TESCO_BLUE, TESCO_RED};
use super::plan::Department;
use glengine::glam::{Vec2, Vec3};
use glengine::render::Print;

const WHITE: u32 = 0xFC_FC_FA;
const YELLOW: u32 = 0xFF_D8_1E;
const OFFER_NAVY: u32 = 0x16_24_5A;

/// A sheet of them, in the order of `Sign`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Ceiling,
    Hello,
    Goodbye,
    CustomerServices,
    ECigarettes,
    ScanAsYouShop,
    Handsets,
    Screen,
    CardAndCash,
    ClubcardPrices,
    LittleHelps,
    TillNumbers,
    TravelMoney,
    PleaseTakeTrolley,
    FandF,
    Bakery,
    FireExit,
    Belt,
    Lift,
    Mobile,
    Deck,
    Planks,
    LowPrice,
    Totem,
    Tobacco,
    Offer,
    Cards,
    Spot,
    Produce,
    Meat,
    Dairy,
    Drink,
    Papers,
    FreshBread,
    Oven,
    Chest0,
    Chest1,
    Chest2,
}

const ALL: [Sign; 38] = [
    Sign::Ceiling,
    Sign::Hello,
    Sign::Goodbye,
    Sign::CustomerServices,
    Sign::ECigarettes,
    Sign::ScanAsYouShop,
    Sign::Handsets,
    Sign::Screen,
    Sign::CardAndCash,
    Sign::ClubcardPrices,
    Sign::LittleHelps,
    Sign::TillNumbers,
    Sign::TravelMoney,
    Sign::PleaseTakeTrolley,
    Sign::FandF,
    Sign::Bakery,
    Sign::FireExit,
    Sign::Belt,
    Sign::Lift,
    Sign::Mobile,
    Sign::Deck,
    Sign::Planks,
    Sign::LowPrice,
    Sign::Totem,
    Sign::Tobacco,
    Sign::Offer,
    Sign::Cards,
    Sign::Spot,
    Sign::Produce,
    Sign::Meat,
    Sign::Dairy,
    Sign::Drink,
    Sign::Papers,
    Sign::FreshBread,
    Sign::Oven,
    Sign::Chest0,
    Sign::Chest1,
    Sign::Chest2,
];

/// What's on the cards of `Sign::Cards`, a row of four after another: what it is, and what it costs.
#[rustfmt::skip]
pub const CARDS: [(&str, &str); 16] = [
    ("Apples", "£1.85"), ("Oranges", "35p"), ("Bananas", "15p"), ("Potatoes", "£1.10"), ("Onions", "95p"), ("Tomatoes", "£2.40"), ("Peppers", "60p"), ("Cabbages", "79p"),
    ("Melons", "£2.25"), ("Tiger Bread", "£1.65"), ("Lemons", "30p"), ("Broccoli", "82p"), ("Cucumbers", "85p"), ("Avocados", "75p"), ("Rolls", "30p"), ("Baguettes", "£1.20"),
];

/// Where the renderer has them: each `Sign` from `first`, then one for each pair of departments across an aisle.
pub struct Signs {
    first: u32,
    aisles: u32,
}

impl Signs {
    /// What there'd be with nowhere to print any, for tests of where things stand.
    #[cfg(test)]
    pub fn blank() -> Signs {
        Signs { first: 0, aisles: 0 }
    }

    pub fn print(&self, sign: Sign) -> u32 {
        self.first + sign as u32
    }

    pub fn aisle(&self, k: usize) -> u32 {
        self.aisles + k as u32
    }
}

/// Words across the middle of a sign `long` times as wide as it's high.
fn centered(print: &mut Print, long: f32, y: f32, tall: f32, weight: f32, color: Vec3, text: &str) {
    let wide = 1.0 / long;
    let length = glengine::render::lettering::text_width(text) * tall * wide;
    let squeeze = (0.92 / length).min(1.0);
    print.text(Vec2::new(0.5 - 0.5 * length * squeeze, y), tall, weight, wide * squeeze, color, text);
}

fn draw(sign: Sign) -> Print {
    let banner = |ground: u32, long: f32, color: u32, text: &str| {
        let mut print = Print::plain(ink(ground));
        centered(&mut print, long, 0.7, 0.44, 0.15, ink(color), text);
        print
    };
    match sign {
        // ribbed steel deck, a rib every 200 mm of its 2.4 m, with the shadow each throws
        Sign::Deck => {
            let paint = |bright: f32| Vec3::new(1.0, 0.97, 0.88) * bright;
            let mut print = Print::plain(paint(0.5));
            for k in 0..12 {
                let x = k as f32 / 12.0;
                print.rect(Vec2::new(x, 0.0), Vec2::new(x + 0.03, 1.0), paint(0.4));
                print.rect(Vec2::new(x + 0.03, 0.0), Vec2::new(x + 0.036, 1.0), paint(0.22));
                print.rect(Vec2::new(x + 0.036, 0.0), Vec2::new(x + 0.05, 1.0), paint(0.56));
            }
            print
        }
        // pale oak boards 150 mm wide, 2.4 m of them, their ends staggered
        Sign::Planks => {
            let mut print = Print::plain(ink(0xC9_A8_7C));
            for row in 0..16 {
                let (top, mut x) = (row as f32 / 16.0, -((row * 7 % 11) as f32) / 13.0);
                let mut k = row * 5;
                while x < 1.0 {
                    let long = 0.52 + 0.06 * (k * 3 % 5) as f32;
                    let shade = [0xD0_B4_8C, 0xCB_AE_85, 0xD4_B9_92, 0xC7_A9_80, 0xCE_B1_89][k % 5];
                    let (low, high) = (Vec2::new(x.max(0.0), top + 0.0012), Vec2::new((x + long - 0.0012).min(1.0), top + 1.0 / 16.0));
                    print.rect(low, high, ink(shade));
                    for line in 0..5 {
                        let y = top + 0.008 + 0.0105 * line as f32 + 0.002 * ((k * 7 + line * 3) % 4) as f32;
                        print.rect(Vec2::new(low.x, y), Vec2::new(high.x, y + 0.0011), ink(shade) * 0.94);
                    }
                    x += long;
                    k += 1;
                }
            }
            print
        }
        // the blades that stand out from the shelves: white, with a red roundel and a tick in it
        Sign::LowPrice => {
            let mut print = Print::plain(ink(WHITE));
            print.ellipse(Vec2::new(0.5, 0.72), Vec2::new(0.44, 0.205), ink(TESCO_RED));
            for k in 0..14 {
                let t = k as f32 / 13.0;
                let at = if t < 0.35 { Vec2::new(0.32, 0.72).lerp(Vec2::new(0.45, 0.785), t / 0.35) } else { Vec2::new(0.45, 0.785).lerp(Vec2::new(0.72, 0.65), (t - 0.35) / 0.65) };
                print.ellipse(at, Vec2::new(0.045, 0.021), ink(WHITE));
            }
            for (y, wide) in [(0.1, 0.6), (0.17, 0.7), (0.24, 0.5), (0.36, 0.66), (0.42, 0.4)] {
                print.rect(Vec2::new(0.5 - 0.5 * wide, y), Vec2::new(0.5 + 0.5 * wide, y + 0.03), ink(0x6A_70_7C));
            }
            print
        }
        // the lit screen by the way in
        Sign::Totem => {
            let mut print = Print::plain(ink(TESCO_BLUE));
            print.rect(Vec2::ZERO, Vec2::new(1.0, 0.2), ink(WHITE));
            tesco(&mut print, Vec2::new(0.12, 0.05), 0.09, 2.3);
            for (y, tall, color, text) in [(0.31, 0.05, WHITE, "We're open"), (0.38, 0.032, WHITE, "Monday to Saturday"), (0.46, 0.05, WHITE, "6am to midnight"), (0.53, 0.032, WHITE, "Sunday 10am to 4pm"), (0.65, 0.035, WHITE, "Electrical"), (0.86, 0.035, WHITE, "Phone shop")] {
                centered(&mut print, 0.43, y, tall, 0.15, ink(color), text);
            }
            print.rect(Vec2::new(0.06, 0.69), Vec2::new(0.94, 0.77), ink(0xD8_2A_6A));
            centered(&mut print, 0.43, 0.745, 0.035, 0.15, ink(WHITE), "F&F clothing");
            print
        }
        // the kiosk's lit shelf of packets
        Sign::Tobacco => {
            let mut print = Print::plain(ink(0xF0_F4_F8));
            for i in 0..26 {
                for j in 0..2 {
                    let low = Vec2::new(0.008 + i as f32 / 26.0, 0.07 + 0.47 * j as f32);
                    let shade = [0xFC_FC_FC, 0xF2_D0_20, 0xE8_EC_F0, 0x6A_A8_5A, 0xD8_DC_E0, 0x3A_6A_A8, 0xF4_F4_F4][(i * 5 + j * 3) % 7];
                    print.rect(low, low + Vec2::new(0.027, 0.36), ink(shade));
                    print.rect(low + Vec2::new(0.005, 0.12), low + Vec2::new(0.022, 0.17), ink(0x50_58_66));
                }
            }
            print
        }
        Sign::Ceiling => {
            // four tiles each way, 600 mm square, in a white grid
            let mut print = Print::plain(Vec3::splat(0.76));
            for i in 0..4 {
                for j in 0..4 {
                    let low = Vec2::new(i as f32, j as f32) * 0.25;
                    print.rect(low + 0.004, low + 0.246, Vec3::splat(0.7 + 0.02 * ((i * 5 + j * 3) % 4) as f32));
                    for k in 0..60 {
                        let spot = low + 0.01 + Vec2::new((k as f32 * 0.618).fract(), (k as f32 * 0.755).fract()) * 0.226;
                        print.ellipse(spot, Vec2::splat(0.0018), Vec3::splat(0.5));
                    }
                }
            }
            print
        }
        Sign::Hello => banner(0x1B_1B_1D, 3.0, WHITE, "HELLO"),
        Sign::Goodbye => banner(TESCO_BLUE, 5.0, WHITE, "Goodbye"),
        Sign::CustomerServices => banner(0xC8_1E_28, 7.0, WHITE, "Customer Services"),
        Sign::ECigarettes => banner(0xE8_EE_F4, 6.0, TESCO_BLUE, "E-Cigarettes"),
        Sign::ScanAsYouShop => {
            let mut print = Print::plain(ink(TESCO_RED));
            centered(&mut print, 3.2, 0.52, 0.42, 0.17, ink(WHITE), "Scan");
            centered(&mut print, 3.2, 0.84, 0.2, 0.15, ink(WHITE), "as you Shop");
            print
        }
        Sign::Handsets => {
            // the wall of handsets in their cradles
            let mut print = Print::plain(ink(0xB8_BE_C6));
            for i in 0..9 {
                for j in 0..5 {
                    let at = Vec2::new((i as f32 + 0.5) / 9.0, (j as f32 + 0.5) / 5.0);
                    print.round_rect(at - Vec2::new(0.042, 0.088), at + Vec2::new(0.042, 0.088), 0.02, ink(0x8E_96_A0));
                    if (i * 7 + j * 3) % 5 != 0 {
                        print.round_rect(at - Vec2::new(0.03, 0.074), at + Vec2::new(0.03, 0.07), 0.014, ink(0x20_24_2C));
                        print.rect(at - Vec2::new(0.021, 0.056), at + Vec2::new(0.021, 0.0), ink(if (i + j) % 4 == 0 { 0x3A_8A_D0 } else { 0x10_14_1C }));
                        print.ellipse(at + Vec2::new(0.0, 0.034), Vec2::splat(0.012), ink(0xC8_3A_3A));
                    }
                }
            }
            print
        }
        Sign::Screen => {
            let mut print = Print::plain(ink(0xF4_F8_FC));
            print.rect(Vec2::ZERO, Vec2::new(1.0, 0.13), ink(WHITE));
            tesco(&mut print, Vec2::new(0.04, 0.03), 0.055, 0.8);
            centered(&mut print, 1.25, 0.42, 0.13, 0.16, ink(TESCO_BLUE), "Hello");
            print.round_rect(Vec2::new(0.25, 0.52), Vec2::new(0.75, 0.68), 0.05, ink(TESCO_BLUE));
            centered(&mut print, 1.25, 0.635, 0.075, 0.18, ink(WHITE), "Start");
            centered(&mut print, 1.25, 0.86, 0.05, 0.15, ink(0x50_58_66), "Scan your Clubcard");
            print
        }
        Sign::CardAndCash => banner(TESCO_BLUE, 3.0, WHITE, "Card & Cash"),
        Sign::ClubcardPrices => {
            // a yellow disc on navy, the way round they are in the survey's sixth, ninth and tenth
            let mut print = Print::plain(ink(OFFER_NAVY));
            print.ellipse(Vec2::splat(0.5), Vec2::splat(0.44), ink(YELLOW));
            centered(&mut print, 1.0, 0.49, 0.13, 0.2, ink(OFFER_NAVY), "Clubcard");
            centered(&mut print, 1.0, 0.68, 0.13, 0.2, ink(OFFER_NAVY), "Prices");
            print
        }
        // two of them in the ninth read "25%"
        Sign::Offer => {
            let mut print = Print::plain(ink(OFFER_NAVY));
            print.ellipse(Vec2::splat(0.5), Vec2::splat(0.44), ink(YELLOW));
            print.title(0.2, 0.8, 0.34, 0.08, 0.16, ink(OFFER_NAVY), "Save");
            print.title(0.14, 0.86, 0.64, 0.25, 0.2, ink(OFFER_NAVY), "25%");
            print.rect(Vec2::new(0.3, 0.72), Vec2::new(0.7, 0.745), ink(OFFER_NAVY));
            print.rect(Vec2::new(0.36, 0.78), Vec2::new(0.64, 0.8), ink(OFFER_NAVY));
            print
        }
        // price cards for things sold loose, sixteen to a sheet
        Sign::Cards => {
            let mut print = Print::plain(ink(WHITE));
            for (k, (name, price)) in CARDS.into_iter().enumerate() {
                let low = Vec2::new((k % 4) as f32, (k / 4) as f32) * 0.25;
                let offer = k % 3 == 1;
                print.rect(low + 0.004, low + 0.246, ink(if offer { YELLOW } else { WHITE }));
                print.rect(low + 0.004, Vec2::new(low.x + 0.246, low.y + 0.07), ink(if offer { OFFER_NAVY } else { 0x2E_7A_3A }));
                print.title(low.x + 0.02, low.x + 0.23, low.y + 0.056, 0.042, 0.18, ink(WHITE), name);
                print.title(low.x + 0.02, low.x + 0.23, low.y + 0.19, 0.09, 0.19, ink(if offer { OFFER_NAVY } else { 0x16_16_18 }), price);
            }
            print
        }
        // stuck on the floor at the start of each aisle: an oval with words too small to read in the photographs
        Sign::Spot => {
            let mut print = Print::clear();
            print.ellipse(Vec2::splat(0.5), Vec2::splat(0.49), ink(0x26_38_7A));
            print.ellipse(Vec2::splat(0.5), Vec2::splat(0.44), ink(0x3A_52_9A));
            for (y, wide) in [(0.36, 0.44), (0.47, 0.6), (0.58, 0.36)] {
                print.rect(Vec2::new(0.5 - 0.5 * wide, y), Vec2::new(0.5 + 0.5 * wide, y + 0.055), ink(WHITE));
            }
            print
        }
        // what's on the fronts of tops: a penguin and a bus, as in the survey's photograph of the clothes, and stripes
        Sign::Chest0 => {
            let mut print = Print::clear();
            print.ellipse(Vec2::new(0.5, 0.56), Vec2::new(0.3, 0.4), ink(0x1E_2A_3A));
            print.ellipse(Vec2::new(0.5, 0.62), Vec2::new(0.2, 0.3), ink(WHITE));
            for x in [0.4, 0.6] {
                print.ellipse(Vec2::new(x, 0.34), Vec2::new(0.07, 0.08), ink(WHITE));
                print.ellipse(Vec2::new(x + 0.01, 0.35), Vec2::new(0.03, 0.035), ink(0x16_16_18));
                print.ellipse(Vec2::new(x, 0.94), Vec2::new(0.1, 0.04), ink(0xF0_9A_2A));
            }
            print.polygon(&[Vec2::new(0.43, 0.41), Vec2::new(0.57, 0.41), Vec2::new(0.5, 0.5)], ink(0xF0_9A_2A));
            print
        }
        Sign::Chest1 => {
            let mut print = Print::clear();
            print.round_rect(Vec2::new(0.06, 0.22), Vec2::new(0.94, 0.78), 0.06, ink(0xC8_2A_32));
            for row in 0..2 {
                for k in 0..4 {
                    let low = Vec2::new(0.12 + 0.2 * k as f32, 0.29 + 0.24 * row as f32);
                    print.rect(low, low + Vec2::new(0.15, 0.13), ink(0xD8_EA_F4));
                }
            }
            for x in [0.26, 0.74] {
                print.ellipse(Vec2::new(x, 0.8), Vec2::splat(0.1), ink(0x1E_1E_22));
                print.ellipse(Vec2::new(x, 0.8), Vec2::splat(0.045), ink(0xC8_C8_CC));
            }
            print
        }
        Sign::Chest2 => {
            let mut print = Print::clear();
            for k in 0..5 {
                let y = 0.08 + 0.18 * k as f32;
                print.rect(Vec2::new(0.0, y), Vec2::new(1.0, y + 0.08), ink([0xF2_C2_30, 0xE8_8A_5A, 0xD8_4A_5A, 0x5A_8A_B8, 0x2A_4A_6A][k]));
            }
            print
        }
        Sign::Produce => department(0x1E_4A_2E, "Fruit & Vegetables"),
        Sign::Meat => department(OFFER_NAVY, "Fresh Meat & Fish"),
        Sign::Dairy => department(OFFER_NAVY, "Milk, Butter & Eggs"),
        Sign::Drink => department(0x5A_10_2C, "Beers, Wines & Spirits"),
        Sign::FreshBread => department(0x3A_24_16, "Baked in store today"),
        // the front pages and covers in the racks by the door
        Sign::Papers => {
            let mut print = Print::plain(ink(0xE8_E6_E0));
            for k in 0..20 {
                let low = Vec2::new((k % 5) as f32 * 0.2 + 0.008, (k / 5) as f32 * 0.25 + 0.01);
                let high = low + Vec2::new(0.184, 0.23);
                let paper = k < 10;
                print.rect(low, high, ink(if paper { 0xF4_F2_EA } else { [0xC8_3A_5A, 0x2A_8A_A8, 0xE8_B8_2A, 0x5A_3A_7A, 0x3A_8A_4A][k % 5] }));
                print.rect(low, Vec2::new(high.x, low.y + 0.05), ink(if paper { [0xC6_1E_26, 0x16_16_18, 0x1E_3A_7A, 0xC6_1E_26, 0x16_16_18][k % 5] } else { 0xFA_FA_F6 }));
                print.rect(low + Vec2::new(0.012, 0.064), low + Vec2::new(0.11, 0.15), ink([0x7A_6A_5A, 0x4A_6A_7A, 0x8A_4A_3A, 0x6A_7A_5A][k % 4]));
                for row in 0..5 {
                    let y = low.y + 0.07 + 0.026 * row as f32;
                    print.rect(Vec2::new(low.x + 0.12, y), Vec2::new(high.x - 0.01, y + 0.012), ink(0x30_30_34));
                }
            }
            print
        }
        // a bank of ovens: glass doors with racks of loaves lit up behind them
        Sign::Oven => {
            let mut print = Print::plain(ink(0x9A_9E_A2));
            for k in 0..2 {
                let low = Vec2::new(0.04 + 0.49 * k as f32, 0.12);
                print.rect(low, low + Vec2::new(0.43, 0.8), ink(0x2A_1A_10));
                for row in 0..6 {
                    let y = low.y + 0.1 + 0.125 * row as f32;
                    print.rect(Vec2::new(low.x + 0.02, y), Vec2::new(low.x + 0.41, y + 0.01), ink(0x8A_7A_6A));
                    for i in 0..5 {
                        print.ellipse(Vec2::new(low.x + 0.06 + 0.077 * i as f32, y - 0.025), Vec2::new(0.034, 0.028), ink(0xC8_7A_2A));
                    }
                }
                print.rect(low + Vec2::new(0.44, 0.2), low + Vec2::new(0.455, 0.6), ink(0xE0_E2_E4));
                print.rect(low - Vec2::new(0.0, 0.09), low + Vec2::new(0.43, -0.03), ink(0x1A_1C_20));
                print.rect(low + Vec2::new(0.3, -0.08), low + Vec2::new(0.4, -0.04), ink(0xE0_4A_2A));
            }
            print
        }
        Sign::LittleHelps => {
            let mut print = Print::plain(ink(0xE8_F0_F6));
            centered(&mut print, 4.0, 0.5, 0.3, 0.13, ink(TESCO_BLUE), "Every little helps");
            tesco(&mut print, Vec2::new(0.42, 0.66), 0.17, 0.25);
            print
        }
        // sixteen to a sheet, for the lit poles at the tills
        Sign::TillNumbers => {
            let mut print = Print::plain(ink(WHITE));
            for k in 0..16 {
                let low = Vec2::new((k % 4) as f32, (k / 4) as f32) * 0.25;
                print.rect(low + 0.008, low + 0.242, ink(TESCO_BLUE));
                print.title(low.x + 0.02, low.x + 0.23, low.y + 0.19, 0.13, 0.17, ink(WHITE), &(k + 1).to_string());
            }
            print
        }
        Sign::TravelMoney => banner(0x1E_6E_4A, 4.0, WHITE, "Travel Money"),
        Sign::PleaseTakeTrolley => {
            let mut print = Print::plain(ink(TESCO_RED));
            centered(&mut print, 2.4, 0.42, 0.17, 0.15, ink(WHITE), "Please take care with");
            centered(&mut print, 2.4, 0.7, 0.17, 0.15, ink(WHITE), "trolleys and children");
            print
        }
        Sign::FandF => {
            let mut print = Print::plain(ink(0x1B_1B_1D));
            for (low, high) in [((0.17, 0.1), (0.83, 0.115)), ((0.17, 0.885), (0.83, 0.9)), ((0.17, 0.1), (0.177, 0.9)), ((0.823, 0.1), (0.83, 0.9))] {
                print.rect(Vec2::from(low), Vec2::from(high), ink(WHITE));
            }
            centered(&mut print, 2.2, 0.735, 0.5, 0.1, ink(WHITE), "F&F");
            print
        }
        Sign::Bakery => banner(0x5A_34_1C, 5.0, 0xF6_E2_B0, "Bakery"),
        Sign::FireExit => {
            let mut print = Print::plain(ink(0x0A_8A_4A));
            centered(&mut print, 3.0, 0.68, 0.36, 0.17, ink(WHITE), "Fire exit");
            print
        }
        Sign::Belt => {
            let mut print = Print::plain(Vec3::splat(0.03));
            for k in 0..32 {
                print.rect(Vec2::new(k as f32 / 32.0, 0.0), Vec2::new((k as f32 + 0.3) / 32.0, 1.0), Vec3::splat(0.045));
            }
            print
        }
        Sign::Lift => banner(TESCO_BLUE, 5.0, WHITE, "Customer Lift"),
        Sign::Mobile => banner(0x10_1C_5A, 5.0, WHITE, "Tesco Mobile"),
    }
}

/// A long board on the wall over a department, with its name in the middle.
fn department(ground: u32, name: &str) -> Print {
    let mut print = Print::plain(ink(ground));
    centered(&mut print, 7.0, 0.68, 0.4, 0.14, ink(WHITE), name);
    print
}

/// The boards over an aisle: pale, with its number on navy in the corner and what's on either side under that. The only one near enough to
/// make out in the survey's photographs is the ninth's, so its colours are found and the rest's a guess.
fn aisle(number: usize, sides: [Department; 2]) -> Print {
    const LONG: f32 = 2.6;
    let mut print = Print::plain(ink(0xE6_E4_DE));
    print.rect(Vec2::ZERO, Vec2::new(0.24, 0.58), ink(OFFER_NAVY));
    print.rect(Vec2::new(0.0, 0.95), Vec2::ONE, ink(OFFER_NAVY));
    let digits = number.to_string();
    let long = glengine::render::lettering::text_width(&digits) * 0.4 / LONG;
    print.text(Vec2::new(0.12 - 0.5 * long, 0.48), 0.4, 0.17, 1.0 / LONG, ink(WHITE), &digits);
    let lines: Vec<&str> = if sides[0] == sides[1] { vec![sides[0].sign()] } else { vec![sides[0].sign(), sides[1].sign()] };
    for (k, line) in lines.iter().enumerate() {
        let y = if lines.len() == 1 { 0.56 } else { 0.4 + 0.36 * k as f32 };
        let tall = (0.68 * LONG / glengine::render::lettering::text_width(line)).min(0.22);
        print.text(Vec2::new(0.285, y), tall, 0.15, 1.0 / LONG, ink(OFFER_NAVY), line);
    }
    print
}

/// Draws all of them, with a board for each numbered aisle between the departments given.
pub fn build(renderer: &mut glengine::render::Renderer, aisles: &[[Department; 2]]) -> Signs {
    let first = renderer.add_prints(&ALL.map(draw));
    let boards: Vec<Print> = aisles.iter().enumerate().map(|(k, &sides)| aisle(k + 1, sides)).collect();
    Signs { first, aisles: renderer.add_prints(&boards) }
}
