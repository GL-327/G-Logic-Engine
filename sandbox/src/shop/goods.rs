//! What the shop sells: about seventy lines, most in a few flavours, in packs of their real size and weight. The own-label ones say
//! Tesco; every other name here is made up.

use super::plan::Department::{self, *};
use glengine::glam::{Vec2, Vec3};
use glengine::packaging::{bag, bottle, can, carton, fruit, roll, tin, Bottle, Detail};
use glengine::physics::{Hull, Rng, Shape};
use glengine::render::lettering::text_width;
use glengine::render::{Material, MeshData, Print, Surface};
use glengine::{Context, Filling, Goods, Substance};
use std::sync::Arc;

/// A colour as it's written for a screen, as light.
pub fn ink(hex: u32) -> Vec3 {
    let channel = |shift: u32| {
        let c = (hex >> shift & 0xff) as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Vec3::new(channel(16), channel(8), channel(0))
}

pub const TESCO_RED: u32 = 0xE1_1A_27;
pub const TESCO_BLUE: u32 = 0x00_53_9F;
const WHITE: u32 = 0xFA_FA_F6;
const BLACK: u32 = 0x16_16_18;
const CREAM: u32 = 0xF4_EA_D2;
const GOLD: u32 = 0xD2_A6_4A;

#[derive(Clone, Copy)]
enum Pack {
    /// Width, height and depth, mm.
    Box(f32, f32, f32),
    /// Film pulled tight round something: a box with less of a shine.
    Bag(f32, f32, f32),
    /// Across and height, mm.
    Tin(f32, f32),
    Can(f32, f32),
    /// Across, height, shape, what shows through it and its cap.
    Bottle(f32, f32, Bottle, u32, u32),
    Glass(f32, f32, Bottle, u32, u32),
    Roll(f32, f32),
    /// Across, how much longer than that it is, how much wider at the top.
    Fruit(f32, f32, f32),
    /// The same lying on its side.
    Lying(f32, f32, f32),
}

/// The picture on the front.
#[derive(Clone, Copy)]
enum Picture {
    Nothing,
    /// A bowl or plate of something.
    Bowl(u32),
    /// Rounds: biscuits, tablets, pizza.
    Rounds(u32),
    Leaf,
    Drops,
    Star,
    Waves,
    Hills,
    Fruits(u32),
    Bars,
    Checks,
    Snow,
}

#[derive(Clone, Copy)]
enum Style {
    /// Tesco's own: white over a picture.
    Own,
    /// A brand's name across a coloured pack.
    Brand,
    /// Dark, with thin gold lettering.
    Finest,
    /// The brown box it all comes in.
    Case,
}

struct Line {
    department: Department,
    brand: &'static str,
    /// What it is, and each flavour with its colour.
    name: &'static str,
    flavours: &'static [(&'static str, u32)],
    pack: Pack,
    grams: f32,
    style: Style,
    /// What's behind the lettering on the front.
    second: u32,
    picture: Picture,
    filling: Filling,
}

const SOLID: Filling = Filling::Solid;
const fn wet(r: f32, g: f32, b: f32, litres: f32) -> Filling {
    Filling::Liquid(Vec3::new(r, g, b), litres)
}
const fn dust(r: f32, g: f32, b: f32) -> Filling {
    Filling::Powder(Vec3::new(r, g, b))
}

macro_rules! lines {
    ($($d:ident $brand:literal $name:literal [$($flavour:literal $color:literal),*] $pack:expr, $grams:literal, $style:ident $second:literal $picture:expr, $filling:expr;)*) => {
        &[$(Line { department: $d, brand: $brand, name: $name, flavours: &[$(($flavour, $color)),*], pack: $pack, grams: $grams, style: Style::$style, second: $second, picture: $picture, filling: $filling }),*]
    };
}

use Pack::{Bag, Bottle as Plastic, Box as Card, Can, Fruit, Glass, Lying, Roll, Tin};
use Picture::*;

#[rustfmt::skip]
const LINES: &[Line] = lines! {
    Tins "TESCO" "Baked Beans" ["In tomato sauce" 0x2E8C86] Tin(75.0, 109.0), 480.0, Own 0xE8772E Bowl(0xC8501E), wet(0.5, 0.12, 0.02, 0.35);
    Tins "HOBLEY'S" "Soup" ["Tomato" 0xC4231C, "Chicken" 0xE0A52A, "Vegetable" 0x4C8A3A] Tin(75.0, 109.0), 470.0, Brand 0xF6EBD0 Bowl(0xD9641E), wet(0.55, 0.14, 0.03, 0.35);
    Tins "TESCO" "Chopped Tomatoes" ["Italian" 0xC0281E] Tin(75.0, 109.0), 470.0, Own 0xD63A28 Fruits(0xC9261A), wet(0.5, 0.05, 0.02, 0.35);
    Tins "TESCO" "Sweetcorn" ["In water" 0x3F8F3A, "Reduced salt" 0x7BB342] Tin(75.0, 82.0), 330.0, Own 0xF2C230 Rounds(0xF0C22A), SOLID;
    Tins "SKIPPER JACK" "Tuna Chunks" ["Brine" 0x1E63A8, "Sunflower oil" 0xE0A020] Tin(86.0, 40.0), 205.0, Brand 0xFFFFFF Waves, SOLID;
    Pasta "TESCO" "Pasta" ["Penne" 0x2B62A6, "Fusilli" 0x2F8A5B, "Spaghetti" 0xB03030] Bag(135.0, 225.0, 62.0), 500.0, Own 0xEBC765 Bars, SOLID;
    Pasta "BENSON'S" "Long Grain Rice" ["Original" 0xE07A1E, "Basmati" 0x7A2E83] Card(140.0, 215.0, 55.0), 1000.0, Brand 0xFFFFFF Hills, dust(0.75, 0.72, 0.62);
    Pasta "CASA ROSSA" "Pasta Sauce" ["Bolognese" 0xB3241C, "Basil" 0x2E7D3A] Glass(82.0, 150.0, Bottle::JAR, 0xA8220F, 0x1E1E1E), 760.0, Brand 0xF6EBD0 Fruits(0xC52A1C), wet(0.5, 0.05, 0.01, 0.45);
    Pasta "KAROO" "Curry Sauce" ["Korma" 0xE0B040, "Tikka Masala" 0xD6541E, "Balti" 0x9C2A22] Glass(80.0, 145.0, Bottle::JAR, 0xC87A28, 0xC0922E), 740.0, Brand 0x3A1650 Bowl(0xD6802A), wet(0.5, 0.22, 0.04, 0.42);
    Cereal "TESCO" "Corn Flakes" ["500g" 0xE4A11E] Card(190.0, 300.0, 72.0), 560.0, Own 0xF2C24A Bowl(0xE8A830), dust(0.8, 0.55, 0.18);
    Cereal "ZOOMERS" "Honey Hoops" ["Honey" 0xF2A81E, "Choco" 0x5B2E1A, "Berry" 0xB8306E] Card(190.0, 290.0, 72.0), 480.0, Brand 0xFFF2C8 Bowl(0xD98E22), dust(0.72, 0.45, 0.14);
    Cereal "WHEATLEY'S" "Whole Wheat Bisks" ["24 pack" 0x2F66B0, "48 pack" 0x1F4C8C] Card(265.0, 190.0, 110.0), 480.0, Brand 0xF3D27A Hills, SOLID;
    Cereal "GLEN MORVEN" "Porridge Oats" ["Original" 0x24477E, "Jumbo" 0x7A3B1C] Card(150.0, 230.0, 90.0), 1050.0, Brand 0xF1E6C8 Hills, dust(0.75, 0.66, 0.5);
    Tea "BRINDLE'S" "Tea Bags" ["240" 0xC4231C, "Decaf" 0x3E8E4E] Card(180.0, 135.0, 125.0), 760.0, Brand 0xFFF4DA Leaf, SOLID;
    Tea "CAFE NOVA" "Instant Coffee" ["Original" 0x7E1F1A, "Gold" 0xB48A2C, "Decaf" 0x2A5C44] Glass(94.0, 165.0, Bottle::JAR, 0x2A140A, 0x5A1814), 560.0, Brand 0xF4E3BC Rounds(0x5A2E16), dust(0.16, 0.07, 0.03);
    Tea "TESCO" "Granulated Sugar" ["1kg" 0x3A7CC0] Card(82.0, 160.0, 62.0), 1010.0, Own 0xBFDCF2 Nothing, dust(0.9, 0.9, 0.9);
    Biscuits "DUNKERS" "Digestives" ["Plain" 0xD9482B, "Milk Chocolate" 0x5B2A6E, "Dark Chocolate" 0x1F3F7A] Card(225.0, 62.0, 62.0), 400.0, Brand 0xF6DFA8 Rounds(0xC98A3C), SOLID;
    Biscuits "TESCO" "Custard Creams" ["400g" 0xE9C24C, "Bourbons" 0x6A3A22, "Ginger Nuts" 0xC96A22] Card(215.0, 58.0, 65.0), 400.0, Own 0xF2D88C Bars, SOLID;
    Biscuits "MRS ALBRIGHTON" "Cakes" ["Cherry Slices" 0xD8486E, "Lemon Slices" 0xE8C832, "Angel Slices" 0xE890B0] Card(225.0, 72.0, 125.0), 260.0, Brand 0xFFFFFF Checks, SOLID;
    Crisps "RIDGEBACKS" "Crisps 6 pack" ["Ready Salted" 0xC6252B, "Cheese & Onion" 0x2A66B5, "Salt & Vinegar" 0x2D8B47, "Prawn" 0xD85A98] Bag(265.0, 320.0, 105.0), 170.0, Brand 0xFFFFFF Star, SOLID;
    Crisps "STACKERS" "Potato Snack" ["Original" 0xC6252B, "Sour Cream" 0x2D8B47, "Paprika" 0xE07A1E] Can(75.0, 235.0), 200.0, Brand 0xFFE9A8 Rounds(0xE6B84A), SOLID;
    Crisps "TESCO" "Tortilla Chips" ["Cool" 0x2F62B0, "Chilli" 0xC2331F] Bag(215.0, 300.0, 85.0), 200.0, Own 0xE9A23A Star, SOLID;
    Sweets "BOURNBROOK" "Milk Chocolate" ["Dairy" 0x4B2A84, "Fruit & Nut" 0x7A2A84, "Caramel" 0xB07A2C, "Whole Nut" 0x2D5E3E] Card(82.0, 165.0, 13.0), 185.0, Brand 0xFFFFFF Waves, SOLID;
    Sweets "JELLY JACKS" "Sweets" ["Babies" 0xE8B024, "Bears" 0x3C9A4C, "Cola" 0x8C2A22, "Sours" 0x8AC43A] Bag(145.0, 195.0, 36.0), 190.0, Brand 0xFFFFFF Fruits(0xE0452C), SOLID;
    Drinks "FIZZWELL" "Cola" ["Original" 0xC41E1E, "Zero" 0x1B1B1D, "Cherry" 0x7E1638] Plastic(104.0, 325.0, Bottle::POP, 0x1C0B06, 0xB01818), 2090.0, Brand 0xFFFFFF Waves, wet(0.07, 0.025, 0.008, 2.0);
    Drinks "FIZZWELL" "Orange" ["Orange" 0xE8761E, "Lemonade" 0x4FA84A, "Limeade" 0x84C22E] Plastic(104.0, 325.0, Bottle::POP, 0xE8821E, 0xE06A14), 2090.0, Brand 0xFFFFFF Fruits(0xF08A1E), wet(0.7, 0.25, 0.02, 2.0);
    Drinks "ASHBECK" "Spring Water 6 x 1.5L" ["Still" 0x2C7FC0, "Sparkling" 0x1F9A78] Card(270.0, 315.0, 180.0), 9200.0, Brand 0xDDF0FA Drops, wet(0.45, 0.5, 0.52, 3.0);
    Drinks "FIZZWELL" "Cola 24 x 330ml" ["Original" 0xC41E1E, "Zero" 0x1B1B1D] Card(400.0, 124.0, 265.0), 8600.0, Brand 0xFFFFFF Waves, wet(0.07, 0.025, 0.008, 1.5);
    Drinks "TESCO" "Orange Squash" ["Double strength" 0xE8821E, "Blackcurrant" 0x4A1E5E] Plastic(92.0, 290.0, Bottle::MILK, 0xE07A18, 0x2C7A3A), 1580.0, Own 0xF6C27A Fruits(0xF08A1E), wet(0.7, 0.25, 0.02, 1.5);
    Beer "BLACK STALLION" "Premium Lager 18 x 440ml" ["Lager" 0x1E6A3A, "Pilsner" 0xB58A2E] Card(395.0, 165.0, 265.0), 8400.0, Brand 0xFFFFFF Star, wet(0.6, 0.38, 0.08, 1.5);
    Beer "STOURPORT" "Bitter 4 pack" ["Best" 0x7A2A1E, "Mild" 0x1B1B1D, "Pale" 0xE0A83A] Card(134.0, 168.0, 134.0), 1860.0, Brand 0xF1E2B8 Hills, wet(0.4, 0.18, 0.04, 1.0);
    Beer "ORCHARD LANE" "Cider" ["Dry" 0xC8A02E, "Berry" 0x9C2A4E] Glass(72.0, 265.0, Bottle::BEER, 0x3A2208, 0xC0A030), 880.0, Brand 0xF6EBD0 Fruits(0xB8342A), wet(0.62, 0.42, 0.1, 0.5);
    Wine "CASTELLO BIANCO" "Pinot Grigio" ["2025" 0xF2EBD8, "Prosecco" 0xE7D9A0] Glass(75.0, 305.0, Bottle::WINE, 0x4E5E1C, 0xC6B23A), 1230.0, Brand 0x3A5A2A Leaf, wet(0.72, 0.66, 0.36, 0.75);
    Wine "RED KOPJE" "Merlot" ["Merlot" 0x6E1C28, "Shiraz" 0x2B1626, "Malbec" 0x1E2A44] Glass(75.0, 305.0, Bottle::WINE, 0x0C1408, 0x5E1420), 1240.0, Brand 0xEDE0C2 Hills, wet(0.16, 0.012, 0.025, 0.75);
    Wine "MARLBOROUGH BAY" "Sauvignon Blanc" ["2025" 0xF6F4EA, "Rose" 0xF0C6C0] Glass(75.0, 305.0, Bottle::WINE, 0x6A7A34, 0xD8DCE0), 1230.0, Brand 0x1E5E74 Waves, wet(0.72, 0.68, 0.42, 0.75);
    Spirits "OLD COVENTRY" "London Dry Gin" ["Dry" 0xDCEAF0, "Pink" 0xF0C2CC] Glass(80.0, 285.0, Bottle::SPIRITS, 0x9ABCC2, 0x22443E), 1190.0, Brand 0x1E5E5A Leaf, wet(0.5, 0.55, 0.55, 0.7);
    Spirits "GLENBRACKEN" "Scotch Whisky" ["Blended" 0xF2E6C8, "12 Years" 0x1E3A2E] Glass(82.0, 285.0, Bottle::SPIRITS, 0x8E4A10, 0x1B1B1D), 1210.0, Brand 0x7A2A1E Hills, wet(0.5, 0.22, 0.04, 0.7);
    Spirits "KOVALEV" "Vodka" ["Original" 0xE8ECF0, "Black" 0x1B1B1D] Glass(80.0, 290.0, Bottle::SPIRITS, 0xB8C8CC, 0xB02020), 1200.0, Brand 0xB02020 Snow, wet(0.5, 0.52, 0.54, 0.7);
    Cleaning "GLEEM" "Kitchen Spray" ["Citrus" 0xF0C81E, "Bathroom" 0x3AA0D8, "Antibac" 0x3CA84C] Plastic(88.0, 270.0, Bottle::SAUCE, 0xE8ECF0, 0xE8501E), 820.0, Brand 0xFFFFFF Star, wet(0.55, 0.6, 0.35, 0.75);
    Cleaning "TESCO" "Thick Bleach" ["Original" 0x2C6AB8, "Pine" 0x2D8B47] Plastic(86.0, 255.0, Bottle::SAUCE, 0x2C6AB8, 0xE8E8E8), 830.0, Own 0xBFD8F0 Drops, wet(0.7, 0.72, 0.5, 0.75);
    Cleaning "SUDS & CO" "Washing Up Liquid" ["Original" 0x3CA84C, "Lemon" 0xF0D030, "Pomegranate" 0xC23A5E] Plastic(68.0, 235.0, Bottle::SAUCE, 0x46B858, 0xF4F4F4), 520.0, Brand 0xFFFFFF Drops, wet(0.12, 0.5, 0.18, 0.45);
    Laundry "BRITEX" "Washing Powder" ["Bio" 0x1E8A4A, "Non-Bio" 0x3A9AD8, "Colour" 0xB8306E] Card(210.0, 265.0, 125.0), 2650.0, Brand 0xFFF04A Star, dust(0.85, 0.88, 0.92);
    Laundry "BRITEX" "Laundry Liquid" ["Bio" 0x1E8A4A, "Non-Bio" 0x3A9AD8] Plastic(124.0, 270.0, Bottle::MILK, 0x1E9A56, 0xF0D030), 1520.0, Brand 0xFFF04A Drops, wet(0.1, 0.4, 0.55, 1.4);
    Laundry "MEADOW" "Fabric Softener" ["Bluebell" 0x5A86D8, "Lavender" 0x8A62B8, "Linen" 0xA8D0E0] Plastic(112.0, 262.0, Bottle::MILK, 0x9AB8E8, 0xF4F4F4), 1240.0, Brand 0xFFFFFF Leaf, wet(0.35, 0.5, 0.75, 1.2);
    Paper "CUSHELLO" "Toilet Tissue 9 rolls" ["White" 0x4A86C8, "Quilted" 0xB88AC8, "Recycled" 0x6AA85A] Bag(335.0, 335.0, 115.0), 950.0, Brand 0xFFFFFF Waves, SOLID;
    Paper "MOPPIT" "Kitchen Roll 2 pack" ["Plain" 0xE8501E, "Patterned" 0x2C9AA8] Bag(235.0, 245.0, 118.0), 420.0, Brand 0xFFFFFF Checks, SOLID;
    Paper "TESCO" "Tissues" ["Regular" 0x5AA8C8, "Balm" 0xD890A8] Card(230.0, 85.0, 115.0), 240.0, Own 0xD8ECF4 Leaf, SOLID;
    Health "TESCO" "Paracetamol" ["500mg" 0xC6252B, "Ibuprofen" 0x2A66B5, "Cold & Flu" 0x3E8E4E] Card(98.0, 62.0, 18.0), 25.0, Own 0xF4F4F0 Rounds(0xF4F4F4), SOLID;
    Health "VITALEX" "Multivitamins" ["A-Z" 0xE8821E, "Vitamin C" 0xF0B01E, "Iron" 0x8C2A3E] Plastic(62.0, 115.0, Bottle::JAR, 0xF4F4F4, 0xE8821E), 160.0, Brand 0xFFFFFF Rounds(0xE8821E), SOLID;
    Health "MINTANE" "Mouthwash" ["Cool Mint" 0x2AA0B8, "Total" 0x6A3AA0] Plastic(72.0, 200.0, Bottle::SAUCE, 0x36C0D0, 0x1B1B1D), 560.0, Brand 0xFFFFFF Drops, wet(0.1, 0.55, 0.6, 0.5);
    Beauty "SILKA" "Shampoo" ["Smooth" 0xD8A048, "Volume" 0x5A9AD0, "Repair" 0x1B1B1D, "Curl" 0xA83A7A] Plastic(66.0, 200.0, Bottle::SAUCE, 0xE8D8C0, 0xF4F4F4), 430.0, Brand 0xFFFFFF Waves, wet(0.75, 0.7, 0.6, 0.4);
    Beauty "PULSE" "Body Spray" ["Storm" 0x1E2A3A, "Ember" 0x8C2A1E, "Ice" 0x9ACCE0] Can(48.0, 160.0), 170.0, Brand 0xE8E8E8 Bars, SOLID;
    Beauty "DENTAGARD" "Toothpaste" ["Whitening" 0xC6252B, "Fresh" 0x2C9AA8, "Sensitive" 0x2A66B5] Card(185.0, 44.0, 38.0), 115.0, Brand 0xFFFFFF Waves, SOLID;
    Baby "SNUGGLEBUMS" "Nappies" ["Size 3" 0x2C9AD0, "Size 4" 0x3CA84C, "Size 5" 0xE8A01E] Bag(330.0, 250.0, 150.0), 1350.0, Brand 0xFFFFFF Star, SOLID;
    Baby "FIRST STEPS" "Infant Milk" ["1" 0x4A86C8, "2" 0x3CA84C, "3" 0xE8A01E] Tin(102.0, 150.0), 950.0, Brand 0xFFFFFF Drops, dust(0.85, 0.82, 0.7);
    Pets "BUSTER" "Dog Food 12 x 400g" ["Beef" 0x9C2A1E, "Chicken" 0xE0A52A] Card(305.0, 110.0, 230.0), 5700.0, Brand 0xFFF2C8 Star, SOLID;
    Pets "WHISKA-WAY" "Cat Pouches" ["Fish" 0x7A3AA0, "Meat" 0xC03A6A] Card(190.0, 135.0, 100.0), 1300.0, Brand 0xFFFFFF Rounds(0xE8C83A), SOLID;
    Pets "BUSTER" "Complete Dry 10kg" ["Beef" 0x9C2A1E, "Puppy" 0x2C9AA8] Bag(370.0, 330.0, 170.0), 10000.0, Brand 0xFFF2C8 Bowl(0x7A4A22), SOLID;
    Dairy "TESCO" "Milk 4 Pints" ["Semi Skimmed" 0x2D9A4A, "Whole" 0x2A62B8, "Skimmed" 0xC6252B] Plastic(124.0, 255.0, Bottle::MILK, 0xF6F6F2, 0x2D9A4A), 2350.0, Own 0xFFFFFF Hills, wet(0.88, 0.88, 0.84, 2.27);
    Dairy "BUTTERLEA" "Spreadable" ["Original" 0xE8C22A, "Lighter" 0x4AA8D0] Card(150.0, 62.0, 110.0), 530.0, Brand 0xFFFFFF Hills, SOLID;
    Dairy "TESCO" "Eggs 12" ["Free Range" 0x7AA83A, "Large" 0xD0822A] Card(300.0, 72.0, 108.0), 800.0, Own 0xE8D8A8 Fruits(0xC88A56), wet(0.8, 0.62, 0.12, 0.3);
    Dairy "VALLEY GOLD" "Orange Juice" ["Smooth" 0xF08A1E, "With bits" 0xE06A14, "Apple" 0x8AB83A] Card(95.0, 200.0, 72.0), 1060.0, Brand 0xFFFFFF Fruits(0xF08A1E), wet(0.8, 0.4, 0.04, 1.0);
    Dairy "PASTURELL" "Cheddar" ["Mature" 0x7A1E2A, "Mild" 0x2A66B5, "Extra Mature" 0x1B1B1D] Card(82.0, 125.0, 48.0), 410.0, Brand 0xF2C84A Hills, SOLID;
    Meat "TESCO" "Beef Mince" ["5% fat" 0x9C1E1E, "12% fat" 0xC0402E] Card(235.0, 165.0, 45.0), 540.0, Own 0xA82A24 Bars, SOLID;
    Meat "TESCO" "Chicken Breast" ["Fillets" 0x2A66B5, "Thighs" 0x3E8E4E] Card(235.0, 165.0, 50.0), 690.0, Own 0xF0C2B0 Bars, SOLID;
    Meat "TESCO FINEST" "Pork Sausages" ["British" 0x1B1B1D] Card(225.0, 150.0, 45.0), 440.0, Finest 0x3A2A1E Bars, SOLID;
    Meat "TESCO" "Salmon Fillets" ["2 pack" 0x1E7A9A, "Cod" 0x3AA0C8] Card(215.0, 160.0, 40.0), 280.0, Own 0xF08A5E Waves, SOLID;
    ReadyMeals "TESCO" "Ready Meal" ["Lasagne" 0xB3241C, "Cottage Pie" 0x7A4A22, "Chicken Tikka" 0xE07A1E, "Macaroni" 0xE8C22A] Card(205.0, 155.0, 45.0), 460.0, Own 0xD88A3A Bowl(0xC8641E), SOLID;
    ReadyMeals "FORNO" "Stonebaked Pizza" ["Margherita" 0xC6252B, "Pepperoni" 0x1B1B1D, "Veggie" 0x3E8E4E] Card(300.0, 300.0, 34.0), 440.0, Brand 0xF6E2B0 Rounds(0xE0903A), SOLID;
    ReadyMeals "TESCO FINEST" "Dine In" ["Beef Bourguignon" 0x1B1B1D, "Fish Pie" 0x1E2A44] Card(205.0, 155.0, 50.0), 520.0, Finest 0x4A2A1E Bowl(0x7A3A1E), SOLID;
    Frozen "POLAR FARM" "Garden Peas" ["Peas" 0x2D9A3A, "Sweetcorn" 0xE8C22A, "Mixed Veg" 0xE07A1E] Bag(225.0, 290.0, 55.0), 900.0, Brand 0xFFFFFF Rounds(0x4AB03A), SOLID;
    Frozen "TESCO" "Oven Chips" ["Straight" 0xE0A01E, "Crinkle" 0xC6502B] Bag(240.0, 325.0, 80.0), 1500.0, Own 0xF2C24A Bars, SOLID;
    Frozen "SKIPPER JACK" "Fish Fingers" ["10 pack" 0x1E63A8, "20 pack" 0x1E4C8C] Card(205.0, 135.0, 50.0), 300.0, Brand 0xF6B83A Waves, SOLID;
    Frozen "GELATERIA" "Ice Cream" ["Vanilla" 0xF2E2A8, "Strawberry" 0xE88AA0, "Chocolate" 0x5B2E1A] Card(180.0, 115.0, 125.0), 950.0, Brand 0x3A1E5E Rounds(0xF6EBD0), SOLID;
    Frozen "FORNO" "Frozen Pizza" ["Cheese" 0xE8A01E, "Pepperoni" 0xB3241C] Card(270.0, 270.0, 38.0), 360.0, Brand 0xFFFFFF Rounds(0xE0903A), SOLID;
    Bakery "HARTWELL'S" "Medium White Bread" ["White" 0xD8362A, "Wholemeal" 0x7A4A22, "Thick" 0x2A66B5] Bag(125.0, 130.0, 260.0), 820.0, Brand 0xF6E2B0 Hills, SOLID;
    Bakery "TESCO" "Soft Rolls 6" ["White" 0x2A66B5, "Brown" 0x7A4A22, "Burger Buns" 0xE0A01E] Bag(265.0, 100.0, 190.0), 370.0, Own 0xE8C080 Rounds(0xD8A050), SOLID;
    Bakery "TESCO" "Croissants 8" ["All butter" 0xD8A02A, "Pain au Chocolat" 0x5B2E1A] Card(270.0, 85.0, 200.0), 360.0, Own 0xE8C080 Bars, SOLID;
    Home "TESCO" "Mug" ["White" 0xEDEDE8, "Navy" 0x1E2A4E, "Sage" 0x9AB09A] Glass(84.0, 98.0, Bottle { label: [0.2, 0.6], shoulder: 0.9, neck: 0.95, neck_width: 0.99 }, 0xEDEDE8, 0xEDEDE8), 340.0, Own 0xFFFFFF Nothing, SOLID;
    Home "HEARTH" "Non-Stick Pan" ["24cm" 0x2A2A2E, "28cm" 0x7A1E1E] Card(300.0, 300.0, 75.0), 1100.0, Brand 0xE8E2D4 Rounds(0x2A2A2E), SOLID;
    Home "TESCO" "Storage Box" ["Large" 0x5AA8C8, "Medium" 0xD890A8] Card(380.0, 230.0, 280.0), 900.0, Own 0xE8F4F8 Nothing, SOLID;
    Electrical "BRAYLEY" "Kettle" ["Black" 0x1B1B1D, "Steel" 0xA8B0B8, "Red" 0xB3241C] Card(230.0, 255.0, 215.0), 1350.0, Brand 0xFFFFFF Star, SOLID;
    Electrical "BRAYLEY" "Toaster" ["2 slice" 0x1E3A5E, "4 slice" 0x1B1B1D] Card(320.0, 225.0, 210.0), 1600.0, Brand 0xFFFFFF Bars, SOLID;
    Electrical "LUMO" "LED Bulb" ["B22" 0xF2C230, "E27" 0x2C9AD0, "GU10" 0x3CA84C] Card(64.0, 115.0, 64.0), 70.0, Brand 0x1B1B1D Star, SOLID;
    Toys "BRICKABLE" "Building Set" ["Castle" 0xC6252B, "Rocket" 0x2A66B5, "Farm" 0x3CA84C] Card(350.0, 250.0, 70.0), 900.0, Brand 0xFFE04A Checks, SOLID;
    Toys "CUDDLE COVE" "Board Game" ["Family" 0x7A3AA0, "Quiz" 0x1E8A8A, "Party" 0xE8501E] Card(270.0, 270.0, 55.0), 850.0, Brand 0xFFFFFF Star, SOLID;
    Stationery "GREEN QUILL" "Paperback" ["The Salt House" 0x1E3A4E, "Dead Reckoning" 0x8C1E1E, "A Late Summer" 0xE8B84A, "Hollow Lane" 0x2A4A2E] Card(129.0, 198.0, 28.0), 260.0, Finest 0x101418 Hills, SOLID;
    Stationery "WEEKLY" "Magazine" ["Gardens" 0x3CA84C, "Homes" 0xD890A8, "Cars" 0xC6252B, "Puzzles" 0xF2C230] Card(212.0, 280.0, 9.0), 190.0, Brand 0xFFFFFF Hills, SOLID;
    Christmas "TESCO" "Christmas Crackers" ["Red" 0xB3142A, "Green" 0x145A32, "Gold" 0xC09A3A] Card(330.0, 215.0, 55.0), 480.0, Finest 0xC09A3A Snow, SOLID;
    Christmas "BOURNBROOK" "Selection Box" ["Large" 0x4B2A84, "Medium" 0xB3142A] Card(235.0, 320.0, 32.0), 230.0, Brand 0xFFFFFF Snow, SOLID;
    Christmas "ROSEBERRY" "Chocolate Tub" ["Assorted" 0x7A1E4E, "Toffee" 0x1E4C8C, "Festive" 0x145A32] Tin(215.0, 110.0), 800.0, Brand 0xF2D27A Star, SOLID;
    Garden "STURDY" "Emulsion Paint" ["Magnolia" 0xF2E2C4, "White" 0xF6F6F4, "Grey" 0x9AA0A8] Tin(175.0, 190.0), 3700.0, Brand 0x1E3A5E Bars, wet(0.85, 0.8, 0.68, 2.5);
    Garden "TORQUEMASTER" "Engine Oil" ["5W-30" 0x1E3A5E, "10W-40" 0xC6252B] Plastic(135.0, 270.0, Bottle::MILK, 0x2A2A2E, 0xE8A01E), 1850.0, Brand 0xF2C230 Bars, wet(0.35, 0.2, 0.03, 2.0);
    Garden "GROWELL" "Compost 40L" ["Multi-purpose" 0x3E7A2E, "Peat free" 0x7A4A22] Bag(420.0, 330.0, 160.0), 11000.0, Brand 0xF2E2B0 Leaf, dust(0.07, 0.045, 0.025);
    Produce "" "Oranges" ["" 0xE8781A] Fruit(78.0, 1.0, 0.0), 190.0, Own 0 Nothing, wet(0.8, 0.35, 0.03, 0.06);
    Produce "" "Apples" ["" 0xA81E1C, "" 0x6E9A24, "" 0xC8862A] Fruit(74.0, 0.92, 0.12), 170.0, Own 0 Nothing, wet(0.7, 0.62, 0.35, 0.04);
    Produce "" "Lemons" ["" 0xEDC21E, "" 0x4E8A22] Fruit(60.0, 1.35, 0.0), 120.0, Own 0 Nothing, wet(0.75, 0.68, 0.2, 0.03);
    Produce "" "Potatoes" ["" 0xA87E48] Fruit(68.0, 1.4, 0.0), 210.0, Own 0 Nothing, SOLID;
    Produce "" "Onions" ["" 0xA8622A, "" 0x6E1E3E] Fruit(72.0, 0.9, -0.1), 160.0, Own 0 Nothing, SOLID;
    Produce "" "Tomatoes" ["" 0xC2200F] Fruit(64.0, 0.85, 0.0), 110.0, Own 0 Nothing, wet(0.55, 0.04, 0.01, 0.05);
    Produce "" "Peppers" ["" 0xB81A12, "" 0xE8A81A, "" 0x2E7A1E] Fruit(82.0, 1.1, 0.14), 170.0, Own 0 Nothing, SOLID;
    Produce "" "Cabbages" ["" 0x7AA04A] Fruit(165.0, 0.92, 0.0), 900.0, Own 0 Nothing, SOLID;
    Produce "" "Melons" ["" 0xD8C04A, "" 0x3E6A2A] Fruit(170.0, 1.05, 0.0), 1700.0, Own 0 Nothing, wet(0.7, 0.2, 0.12, 0.6);
    Produce "" "Pears" ["" 0xA8A83A] Fruit(68.0, 1.35, -0.32), 170.0, Own 0 Nothing, SOLID;
    Produce "" "Carrots" ["" 0xE0701A] Lying(38.0, 4.2, 0.4), 90.0, Own 0 Nothing, SOLID;
    Tins "TESCO" "Beans" ["Kidney" 0x8A2A2A, "Chickpeas" 0xC89A4A, "Butter" 0xD8C890] Tin(75.0, 109.0), 400.0, Own 0xD0A060 Rounds(0xA84A2A), wet(0.3, 0.12, 0.05, 0.2);
    Tins "HOBLEY'S" "Spaghetti Hoops" ["Tomato" 0xD8641E] Tin(75.0, 109.0), 470.0, Brand 0xFFE9A8 Rounds(0xF0A03A), wet(0.5, 0.14, 0.03, 0.3);
    Tins "TESCO" "Peaches" ["In juice" 0xF0A83A, "Pineapple" 0xE8C832] Tin(82.0, 102.0), 480.0, Own 0xF6D27A Fruits(0xF0983A), wet(0.7, 0.45, 0.12, 0.3);
    Pasta "KAROO" "Microwave Rice" ["Pilau" 0xE0B040, "Egg Fried" 0x3E8E4E, "Mexican" 0xC2331F] Bag(135.0, 178.0, 34.0), 250.0, Brand 0xFFFFFF Bowl(0xE8D8A0), SOLID;
    Pasta "TESCO" "Olive Oil" ["Extra Virgin" 0x5A7A1E, "Mild" 0xD8B83A] Glass(74.0, 262.0, Bottle::SPIRITS, 0x6A7A14, 0x1E3A1E), 860.0, Own 0xD8E0A0 Leaf, wet(0.45, 0.42, 0.04, 0.5);
    Pasta "PEKING HOUSE" "Noodles" ["Egg" 0xE8B01E, "Rice" 0x2C9AA8, "Udon" 0xB3241C] Bag(150.0, 190.0, 58.0), 300.0, Brand 0x1B1B1D Waves, SOLID;
    Cereal "TESCO" "Granola" ["Nut" 0xA86A2A, "Berry" 0x9C2A5E] Bag(165.0, 245.0, 78.0), 500.0, Own 0xE8C89A Bowl(0xB87A3A), dust(0.6, 0.42, 0.2);
    Cereal "ZOOMERS" "Cereal Bars" ["Honey" 0xF2A81E, "Choco" 0x5B2E1A] Card(165.0, 118.0, 42.0), 140.0, Brand 0xFFF2C8 Bars, SOLID;
    Tea "BRINDLE'S" "Hot Chocolate" ["Classic" 0x5B2A6E, "Light" 0x2A66B5] Tin(92.0, 142.0), 480.0, Brand 0xF6EBD0 Bowl(0x6A3A1E), dust(0.25, 0.12, 0.06);
    Tea "CAFE NOVA" "Coffee Pods" ["Latte" 0xC89A5A, "Americano" 0x2A140A, "Lungo" 0x7E1F1A] Card(168.0, 112.0, 88.0), 240.0, Brand 0xF4E3BC Rounds(0x5A2E16), SOLID;
    Biscuits "DUNKERS" "Chocolate Fingers" ["Milk" 0x5B2A6E, "White" 0xE8DCC0] Card(190.0, 128.0, 30.0), 120.0, Brand 0xF6DFA8 Bars, SOLID;
    Biscuits "OATFIELD" "Crackers" ["Cream" 0x2A8A4A, "Oatcakes" 0xC89A3A, "Seeded" 0x7A4A22] Card(82.0, 200.0, 62.0), 230.0, Brand 0xFFF4DA Rounds(0xE0B870), SOLID;
    Crisps "RIDGEBACKS" "Sharing Bag" ["Ready Salted" 0xC6252B, "Cheese & Onion" 0x2A66B5, "Flamed Steak" 0x5B2E1A] Bag(215.0, 285.0, 92.0), 160.0, Brand 0xFFFFFF Star, SOLID;
    Crisps "NUTTERY" "Peanuts" ["Salted" 0xC6252B, "Dry Roasted" 0xB06A2A, "Cashews" 0x1E4C8C] Bag(150.0, 205.0, 48.0), 300.0, Brand 0xFFF2C8 Rounds(0xD8A050), SOLID;
    Sweets "BOURNBROOK" "Bars 4 pack" ["Nutty" 0x7A2A1E, "Crunch" 0xE0A01E, "Mint" 0x1E8A6A, "Wafer" 0xC6252B] Bag(175.0, 105.0, 28.0), 170.0, Brand 0xFFFFFF Star, SOLID;
    Sweets "TESCO" "Sweet Tub" ["Mix" 0xD85A98, "Chews" 0x2C9AD0] Tin(105.0, 120.0), 500.0, Own 0xF8C8D8 Fruits(0xE8564A), SOLID;
    Drinks "VOLT" "Energy Drink" ["Original" 0x1B1B1D, "Sugar Free" 0x2C7FC0, "Tropical" 0xE8A01E] Can(66.0, 168.0), 520.0, Brand 0xC6F02A Star, wet(0.7, 0.6, 0.1, 0.5);
    Drinks "VALLEY GOLD" "Apple Juice" ["Cloudy" 0x8AB83A, "Cranberry" 0x9C1E3A, "Pineapple" 0xE8C22A] Card(98.0, 235.0, 72.0), 1050.0, Brand 0xFFFFFF Fruits(0xA8C83A), wet(0.6, 0.45, 0.08, 1.0);
    Beer "HOP YARD" "Craft Ale" ["IPA" 0x2A7A6A, "Stout" 0x2A1A14, "Pale" 0xE8903A, "Porter" 0x5A2A3E] Can(66.0, 122.0), 360.0, Brand 0xF4E8C8 Leaf, wet(0.5, 0.28, 0.06, 0.33);
    Beer "BLACK STALLION" "Lager 12 bottles" ["Lager" 0x1E6A3A, "Zero" 0x2C7FC0] Card(270.0, 205.0, 200.0), 6800.0, Brand 0xFFFFFF Star, wet(0.6, 0.38, 0.08, 1.5);
    Wine "VAL D'OISY" "Champagne" ["Brut" 0x1E3A2E, "Rose" 0xE0A8A0] Glass(88.0, 310.0, Bottle::WINE, 0x1E2A14, 0xC8A84A), 1600.0, Finest 0xC8A84A Star, wet(0.72, 0.66, 0.36, 0.75);
    Spirits "SPICED PARROT" "Rum" ["Spiced" 0xB3241C, "White" 0xE8E8E4, "Dark" 0x2A140A] Glass(82.0, 280.0, Bottle::SPIRITS, 0x9A4A10, 0x1B1B1D), 1200.0, Brand 0xF2D27A Waves, wet(0.45, 0.2, 0.04, 0.7);
    Spirits "VELVET FOX" "Cream Liqueur" ["Original" 0x5B3A22, "Coffee" 0x2A1A14] Glass(84.0, 250.0, Bottle::SPIRITS, 0x3A2416, 0xC8A84A), 1300.0, Brand 0xF0E2C0 Hills, wet(0.6, 0.48, 0.34, 0.7);
    Cleaning "SUDS & CO" "Dishwasher Tablets" ["All in one" 0x2C6AB8, "Lemon" 0xE8C832] Card(195.0, 165.0, 85.0), 780.0, Brand 0xFFFFFF Rounds(0x4A9AD8), SOLID;
    Cleaning "GLEEM" "Wipes" ["Antibac" 0x3CA84C, "Lavender" 0x8A62B8] Bag(210.0, 130.0, 60.0), 420.0, Brand 0xFFFFFF Drops, SOLID;
    Laundry "BRITEX" "Capsules" ["Bio" 0x1E8A4A, "Colour" 0xB8306E] Card(190.0, 130.0, 110.0), 900.0, Brand 0xFFF04A Rounds(0x4A9AD8), SOLID;
    Health "TESCO" "Plasters" ["Fabric" 0xE0B890, "Waterproof" 0x3A9AD8] Card(110.0, 90.0, 30.0), 40.0, Own 0xF4E0D0 Bars, SOLID;
    Health "SNIFFLE" "Throat Sweets" ["Honey" 0xE8A01E, "Menthol" 0x2C9AA8, "Cherry" 0x9C1E3A] Card(125.0, 78.0, 25.0), 60.0, Brand 0xFFFFFF Drops, SOLID;
    Beauty "SILKA" "Shower Gel" ["Coconut" 0xF0E8D8, "Mint" 0x3CA88C, "Mango" 0xF0A03A] Plastic(68.0, 215.0, Bottle::SAUCE, 0xE8F0EC, 0x2A2A2E), 460.0, Brand 0xFFFFFF Leaf, wet(0.7, 0.75, 0.7, 0.4);
    Beauty "TESCO" "Cotton Wool" ["Balls" 0x9ACCE0, "Pads" 0xE8B0C0] Bag(180.0, 200.0, 90.0), 100.0, Own 0xF4F8FA Rounds(0xF4F4F4), SOLID;
    Baby "SNUGGLEBUMS" "Baby Wipes" ["Sensitive" 0x9ACCE0, "Fresh" 0x8AC43A] Bag(200.0, 105.0, 62.0), 480.0, Brand 0xFFFFFF Drops, SOLID;
    Pets "BUSTER" "Dog Chews" ["Beef" 0x9C2A1E, "Dental" 0x2C9AA8, "Chicken" 0xE0A52A] Bag(150.0, 220.0, 40.0), 200.0, Brand 0xFFF2C8 Bars, SOLID;
    Dairy "PASTURELL" "Yoghurt 4 pack" ["Strawberry" 0xE8567A, "Peach" 0xF0A05A, "Vanilla" 0xF2E2A8] Card(135.0, 72.0, 130.0), 500.0, Brand 0xFFFFFF Fruits(0xE8564A), wet(0.85, 0.6, 0.6, 0.4);
    Dairy "BUTTERLEA" "Butter" ["Salted" 0xE8C22A, "Unsalted" 0xB8D0E0] Card(112.0, 40.0, 66.0), 250.0, Brand 0xFFFFFF Hills, SOLID;
    Dairy "TESCO" "Double Cream" ["300ml" 0x3A7CC0, "Single" 0x9ACCE0] Plastic(74.0, 108.0, Bottle::JAR, 0xF6F6F2, 0x3A7CC0), 320.0, Own 0xFFFFFF Waves, wet(0.9, 0.88, 0.8, 0.3);
    Meat "TESCO" "Smoked Bacon" ["Back" 0xB3241C, "Streaky" 0xE07A1E] Card(210.0, 160.0, 25.0), 300.0, Own 0xD8605A Bars, SOLID;
    Meat "TESCO" "Sliced Ham" ["Honey" 0xE0A52A, "Turkey" 0x3A7CC0, "Beef" 0x7A2A1E] Card(180.0, 180.0, 16.0), 150.0, Own 0xF0B0A8 Rounds(0xF0A8A0), SOLID;
    ReadyMeals "TESCO" "Sandwich" ["Chicken" 0x3E8E4E, "Ham & Cheese" 0xE0A52A, "Tuna" 0x2A66B5, "BLT" 0xC6252B] Card(130.0, 130.0, 72.0), 200.0, Own 0xE8D0A0 Bars, SOLID;
    ReadyMeals "TESCO" "Fresh Soup" ["Tomato" 0xC4231C, "Leek" 0x6AA85A, "Carrot" 0xE07A1E] Plastic(104.0, 118.0, Bottle::JAR, 0xD8641E, 0xF4F4F4), 640.0, Own 0xF6EBD0 Bowl(0xD9641E), wet(0.55, 0.2, 0.04, 0.6);
    Frozen "POLAR FARM" "Summer Fruits" ["Berries" 0x7A1E4E, "Mango" 0xF0A03A] Bag(200.0, 250.0, 60.0), 500.0, Brand 0xFFFFFF Fruits(0xA81E3E), SOLID;
    Frozen "GELATERIA" "Ice Cream Cones" ["Classic" 0x3A66B5, "Mint" 0x3CA88C] Card(225.0, 190.0, 110.0), 480.0, Brand 0xF6EBD0 Star, SOLID;
    Bakery "HARTWELL'S" "Crumpets 6" ["Original" 0xC8641E, "Muffins" 0x7A4A22, "Teacakes" 0x9C2A3E] Bag(200.0, 105.0, 105.0), 330.0, Brand 0xF6E2B0 Rounds(0xD8A050), SOLID;
    Bakery "TESCO" "Tortilla Wraps" ["Plain" 0x2A66B5, "Wholemeal" 0x7A4A22] Bag(235.0, 235.0, 28.0), 480.0, Own 0xF0DCB0 Rounds(0xE8C890), SOLID;
    Home "GLOW" "Candle" ["Vanilla" 0xF2E2C4, "Linen" 0xB8D0E0, "Fig" 0x5A2A4E] Glass(84.0, 92.0, Bottle { label: [0.2, 0.7], shoulder: 0.9, neck: 0.95, neck_width: 0.98 }, 0xE8E0D0, 0x3A2A1E), 420.0, Brand 0xFFFFFF Leaf, SOLID;
    Home "TESCO" "Bath Towel" ["White" 0xF0F0EC, "Navy" 0x1E2A4E, "Blush" 0xE0B0A8, "Sage" 0x9AB09A] Bag(300.0, 95.0, 240.0), 480.0, Own 0xF4F4F0 Nothing, SOLID;
    Electrical "LUMO" "Batteries" ["AA 8" 0xD8A01E, "AAA 8" 0x1E3A5E, "9V" 0xC6252B] Card(95.0, 135.0, 22.0), 200.0, Brand 0x1B1B1D Bars, SOLID;
    Electrical "TONEWORKS" "Headphones" ["Black" 0x1B1B1D, "White" 0xE8E8E4, "Blue" 0x2C6AB8] Card(180.0, 210.0, 85.0), 380.0, Brand 0xFFFFFF Rounds(0x3A3A40), SOLID;
    Toys "WHEELIES" "Toy Cars 5 pack" ["Street" 0xC6252B, "Rescue" 0x2A66B5, "Farm" 0x3CA84C] Card(260.0, 170.0, 48.0), 260.0, Brand 0xF2C230 Waves, SOLID;
    Toys "CUDDLE COVE" "Jigsaw" ["Seaside" 0x2C9AD0, "Dinosaurs" 0x3CA84C] Card(240.0, 170.0, 45.0), 420.0, Brand 0xFFFFFF Hills, SOLID;
    Stationery "TESCO" "Notebook" ["Blue" 0x2A66B5, "Red" 0xC6252B, "Green" 0x3CA84C, "Black" 0x1B1B1D] Card(148.0, 210.0, 12.0), 240.0, Own 0xD8E4F0 Nothing, SOLID;
    Christmas "TESCO" "Baubles 20" ["Red" 0xB3142A, "Silver" 0xB8C0C8, "Gold" 0xC09A3A] Card(260.0, 190.0, 70.0), 260.0, Own 0xF4E8E0 Rounds(0xB3142A), SOLID;
    Garden "STURDY" "Tool Set" ["Screwdrivers" 0xE8A01E, "Sockets" 0x1E3A5E] Card(290.0, 200.0, 45.0), 900.0, Brand 0x1B1B1D Bars, SOLID;
    Produce "TESCO" "Strawberries" ["400g" 0xC6252B, "Raspberries" 0xB8305E, "Blueberries" 0x2A3A7A] Card(185.0, 78.0, 115.0), 430.0, Own 0xF0B0A8 Fruits(0xD8221C), wet(0.6, 0.04, 0.04, 0.05);
    Produce "TESCO" "Salad" ["Rocket" 0x3E8E3A, "Iceberg" 0x8AC43A, "Spinach" 0x1E5E2A] Bag(200.0, 230.0, 80.0), 130.0, Own 0x9AC85A Leaf, SOLID;
    Produce "TESCO" "Mushrooms" ["Closed cup" 0xC8A878, "Chestnut" 0x8A5A32] Card(170.0, 75.0, 120.0), 270.0, Own 0xE8DCC8 Rounds(0xE0D0B8), SOLID;
    Produce "" "Bananas" ["" 0xE8C41E] Lying(40.0, 4.4, -0.1), 150.0, Own 0 Nothing, SOLID;
    Produce "" "Cucumbers" ["" 0x1E5A22, "" 0x4E8A2A] Lying(46.0, 6.0, 0.0), 350.0, Own 0 Nothing, SOLID;
    Produce "" "Broccoli" ["" 0x2E5E26, "" 0xE8E4D0] Fruit(120.0, 0.95, 0.35), 380.0, Own 0 Nothing, SOLID;
    Produce "" "Avocados" ["" 0x2A3216, "" 0x4E6A2A] Fruit(70.0, 1.35, -0.25), 190.0, Own 0 Nothing, SOLID;
    Loaves "" "Baguettes" ["" 0xB8742E, "" 0x9A5A22] Lying(68.0, 7.4, 0.0), 260.0, Own 0 Nothing, SOLID;
    Loaves "" "Tiger Bread" ["" 0xC8893A, "" 0xA8642A] Fruit(190.0, 0.62, 0.0), 800.0, Own 0 Nothing, SOLID;
    Loaves "" "Rolls" ["" 0xC8924A, "" 0xE0BE86, "" 0x7A4A22] Fruit(98.0, 0.68, 0.0), 70.0, Own 0 Nothing, SOLID;
    Loaves "" "Doughnuts" ["" 0xE89AB0, "" 0x5A2E18, "" 0xE0A860] Fruit(92.0, 0.52, 0.0), 60.0, Own 0 Nothing, SOLID;
    Stock "TESCO" "24 x 400g" ["Tins" 0x2A66B5, "Jars" 0x3E8E4E] Card(400.0, 235.0, 300.0), 11000.0, Case 0 Nothing, SOLID;
    Stock "TESCO" "12 pack" ["Bottles" 0xC6252B, "Cartons" 0x7A4A22] Card(330.0, 310.0, 250.0), 8000.0, Case 0 Nothing, SOLID;
    Stock "BUTTERLEA" "Outer" ["48" 0xE0A01E, "36" 0x2A8A4A] Card(385.0, 165.0, 290.0), 5000.0, Case 0 Nothing, SOLID;
    Stock "RIDGEBACKS" "Outer" ["Crisps" 0xC6252B, "Snacks" 0x2A66B5] Card(480.0, 360.0, 320.0), 1800.0, Case 0 Nothing, SOLID;
    Paper "" "Wrapping Paper" ["" 0xB3142A, "" 0x145A32] Roll(58.0, 700.0), 260.0, Own 0 Nothing, SOLID;
};

/// What a department's shelves are stocked from: each of its lines, as the context's goods for each flavour.
pub struct Catalogue {
    lines: Vec<(Department, Vec<usize>)>,
    /// What each of the context's goods costs, in pence.
    pub prices: Vec<u32>,
}

/// About what one of a line costs, pence: so much for the pack and so much a kilo, by what it is. Estimates.
fn price(line: &Line, flavour: usize) -> u32 {
    let (pack, kilo) = match line.department {
        Produce | Loaves => (12.0, 190.0),
        Drinks => (110.0, 42.0),
        Beer => (300.0, 120.0),
        Wine => (650.0, 60.0),
        Spirits => (1500.0, 120.0),
        Health => (90.0, 900.0),
        Beauty => (180.0, 500.0),
        Home | Toys => (500.0, 700.0),
        Electrical => (450.0, 1500.0),
        Stationery => (450.0, 900.0),
        Pets => (150.0, 170.0),
        Laundry | Cleaning => (130.0, 260.0),
        Garden => (400.0, 130.0),
        Christmas => (250.0, 550.0),
        Meat => (160.0, 620.0),
        Tins | Pasta | Bakery => (45.0, 130.0),
        _ => (90.0, 340.0),
    };
    let own = if matches!(line.style, Style::Own) { 0.72 } else { 1.0 };
    let pence = (pack + kilo * line.grams / 1000.0) * own * (1.0 + 0.04 * flavour as f32);
    // the way prices are: a round five, or that less a penny
    let round = (pence / 5.0).round() as u32 * 5;
    if round > 200 && round.is_multiple_of(50) { round - 1 } else { round.max(15) }
}

impl Catalogue {
    pub fn of(&self, department: Department) -> impl Iterator<Item = &[usize]> {
        self.lines.iter().filter(move |l| l.0 == department).map(|l| &l.1[..])
    }
}

/// Lays words out in up to three lines between `left` and `right`, as big as they'll go within `tall`, each letter `wide` times as
/// wide as it's drawn, and gives the height used. `top` is the top of the first line.
#[allow(clippy::too_many_arguments)]
fn words(print: &mut Print, left: f32, right: f32, top: f32, tall: f32, weight: f32, wide: f32, color: Vec3, text: &str) -> f32 {
    let parts: Vec<&str> = text.split(' ').collect();
    let room = right - left;
    let mut best: (f32, Vec<String>) = (0.0, Vec::new());
    // every way of breaking it into one, two or three lines
    let n = parts.len();
    for a in 1..=n {
        for b in a..=n {
            let lines: Vec<String> = [&parts[..a], &parts[a..b], &parts[b..]].iter().filter(|l| !l.is_empty()).map(|l| l.join(" ")).collect();
            let widest = lines.iter().map(|l| text_width(l) + weight).fold(0.0, f32::max);
            let size = (room / (widest * wide)).min(tall / (1.32 * lines.len() as f32 - 0.32));
            if size > best.0 {
                best = (size, lines);
            }
        }
    }
    let (size, lines) = best;
    for (k, line) in lines.iter().enumerate() {
        let long = text_width(line) * size * wide;
        print.text(Vec2::new(0.5 * (left + right - long), top + size * (1.0 + 1.32 * k as f32)), size, weight, wide, color, line);
    }
    size * (1.32 * lines.len() as f32 - 0.32)
}

/// The picture on the lower part of a front, between `top` and `bottom`.
fn picture(print: &mut Print, what: Picture, top: f32, bottom: f32, wide: f32, rng: &mut Rng) {
    let (middle, tall) = (Vec2::new(0.3125, 0.5 * (top + bottom)), bottom - top);
    // round on the pack, whatever shape its front is
    let disc = |r: f32| Vec2::new((r * wide).min(0.29), r);
    let paler = |c: Vec3| (c * 1.5 + 0.06).min(Vec3::ONE);
    match what {
        Picture::Nothing => {}
        Picture::Bowl(food) => {
            let (food, r) = (ink(food), tall * 0.42);
            print.ellipse(middle + Vec2::Y * tall * 0.05, disc(r) * Vec2::new(1.12, 1.12), ink(0x2A2A30) * 0.6);
            print.ellipse(middle, disc(r) * 1.1, ink(0xF2F0EA));
            print.ellipse(middle, disc(r) * 0.86, food * 0.7);
            for _ in 0..46 {
                let at = Vec2::from_angle(rng.f32() * std::f32::consts::TAU) * rng.f32().sqrt() * 0.74;
                print.ellipse(middle + disc(r) * at, disc(r * rng.range(0.08, 0.16)), if rng.f32() < 0.5 { food } else { paler(food) });
            }
        }
        Picture::Rounds(stuff) => {
            let stuff = ink(stuff);
            for k in 0..5 {
                let at = middle + Vec2::new((k as f32 - 2.0) * 0.11, if k % 2 == 0 { 0.1 } else { -0.12 } * tall);
                let r = tall * 0.3;
                print.ellipse(at + Vec2::new(0.0, r * 0.1), disc(r), stuff * 0.4);
                print.ellipse(at, disc(r), stuff);
                print.ellipse(at - Vec2::new(0.0, r * 0.08), disc(r) * 0.8, paler(stuff));
                for _ in 0..7 {
                    let spot = Vec2::from_angle(rng.f32() * std::f32::consts::TAU) * rng.f32().sqrt() * 0.62;
                    print.ellipse(at + disc(r) * spot, disc(r * 0.07), stuff * 0.6);
                }
            }
        }
        Picture::Fruits(skin) => {
            let skin = ink(skin);
            for (x, y, r) in [(-0.13, 0.1, 0.3), (0.13, 0.12, 0.28), (0.0, -0.06, 0.34)] {
                let at = middle + Vec2::new(x, y * tall);
                let r = r * tall;
                print.ellipse(at, disc(r), skin * 0.62);
                print.ellipse(at - Vec2::new(r * 0.06, r * 0.07), disc(r) * 0.92, skin);
                print.ellipse(at - disc(r) * 0.38, disc(r * 0.2), paler(paler(skin)));
            }
            print.polygon(&[middle + Vec2::new(0.0, -0.36 * tall), middle + Vec2::new(0.12, -0.5 * tall), middle + Vec2::new(0.05, -0.3 * tall)], ink(0x3E8E3A));
        }
        Picture::Leaf => {
            for (turn, green) in [(-0.7f32, 0x2E7A34), (0.0, 0x4FA048), (0.7, 0x2E7A34)] {
                let way = Vec2::new(turn.sin(), -turn.cos());
                let root = middle + Vec2::Y * tall * 0.36;
                let side = Vec2::new(-way.y, way.x);
                let at = |along: f32, out: f32| root + (way * along + side * out) * tall * 0.75 * Vec2::new(wide.min(1.2), 1.0);
                print.polygon(&[at(0.0, 0.0), at(0.35, 0.16), at(0.7, 0.13), at(1.0, 0.0), at(0.7, -0.13), at(0.35, -0.16)], ink(green));
                print.polygon(&[at(0.0, 0.008), at(0.92, 0.004), at(0.92, -0.004), at(0.0, -0.008)], ink(0xBFE0A0));
            }
        }
        Picture::Drops => {
            for _ in 0..9 {
                let at = Vec2::new(rng.range(0.06, 0.56), rng.range(top + 0.15 * tall, bottom - 0.12 * tall));
                let r = tall * rng.range(0.06, 0.15);
                print.polygon(&[at + Vec2::new(-0.8 * r * wide, -0.3 * r), at - Vec2::Y * r * 2.2, at + Vec2::new(0.8 * r * wide, -0.3 * r)], ink(0x5AB4E0));
                print.ellipse(at, disc(r), ink(0x5AB4E0));
                print.ellipse(at - disc(r) * 0.3, disc(r) * 0.3, ink(0xE8F6FC));
            }
        }
        Picture::Star => {
            let burst = |r: f32| -> Vec<Vec2> { (0..28).map(|k| middle + disc(1.0) * Vec2::from_angle(k as f32 * 0.2244) * if k % 2 == 0 { r } else { r * 0.72 }).collect() };
            print.polygon(&burst(tall * 0.52), ink(0xFFF3B0));
            print.polygon(&burst(tall * 0.4), ink(0xF2B01E));
            print.ellipse(middle, disc(tall * 0.2), ink(0xE8501E));
        }
        Picture::Waves => {
            for k in 0..4 {
                let y = top + tall * (0.25 + 0.2 * k as f32);
                let shade = ink([0xD8ECF8, 0x8CC4EA, 0x4A94D0, 0x2A66A8][k]);
                let mut edge: Vec<Vec2> = (0..=24).map(|i| Vec2::new(i as f32 / 24.0 * 0.625, y + 0.05 * tall * (i as f32 * 0.9 + k as f32 * 1.7).sin())).collect();
                edge.extend([Vec2::new(0.625, bottom), Vec2::new(0.0, bottom)]);
                print.polygon(&edge, shade);
            }
        }
        Picture::Hills => {
            print.ellipse(middle + Vec2::new(0.12, -0.2 * tall), disc(tall * 0.18), ink(0xF6D050));
            for (x, y, r, shade) in [(0.1, 0.72, 0.42, 0x7AA84A), (0.55, 0.78, 0.46, 0x5A8E3A), (0.3, 1.0, 0.44, 0x3E6E2A)] {
                let at = Vec2::new(x, top + tall * y);
                print.paint(Vec2::new(0.0, top), Vec2::new(0.625, bottom), ink(shade), |p| (0.5 - (((p - at) / Vec2::new(r, r * tall * 0.9)).length() - 1.0) * 60.0).clamp(0.0, 1.0));
            }
        }
        Picture::Bars => {
            for k in 0..6 {
                let y = top + tall * (0.12 + 0.14 * k as f32);
                let slant = 0.05 * tall;
                let shade = ink([0xD8A050, 0xB86A2A, 0xE8C07A][k % 3]);
                let (a, b) = (0.09 + 0.02 * (k % 2) as f32, 0.53);
                print.polygon(&[Vec2::new(a, y + slant), Vec2::new(b, y), Vec2::new(b, y + 0.085 * tall), Vec2::new(a, y + 0.085 * tall + slant)], shade);
            }
        }
        Picture::Checks => {
            for i in 0..8 {
                for j in 0..5 {
                    if (i + j) % 2 == 0 {
                        let low = Vec2::new(i as f32 * 0.0781, top + tall * j as f32 / 5.0);
                        print.rect(low, low + Vec2::new(0.0781, tall / 5.0), ink([0xE8501E, 0xF2C230, 0x2A8AC8][(i * 3 + j) % 3]));
                    }
                }
            }
        }
        Picture::Snow => {
            for _ in 0..34 {
                let r = rng.range(0.006, 0.02);
                print.ellipse(Vec2::new(rng.range(0.02, 0.6), rng.range(top, bottom)), disc(r), ink(0xF4F8FC));
            }
            print.ellipse(Vec2::new(0.31, bottom + 0.1 * tall), Vec2::new(0.42, 0.3 * tall), ink(0xF4F8FC));
        }
    }
}

fn readable_on(ground: Vec3) -> Vec3 {
    if ground.dot(Vec3::new(0.21, 0.72, 0.07)) > 0.3 { ink(BLACK) } else { ink(WHITE) }
}

/// Everything printed on one pack. `wide` is how much wider than the print a thing drawn round has to be to come out round.
fn pack_print(line: &Line, flavour: &str, color: u32, wide: f32, seed: u64) -> Print {
    let mut rng = Rng::new(seed);
    let (ground, second) = (ink(color), ink(line.second));
    const R: f32 = 0.625;
    let mut print;
    match line.style {
        Style::Own => {
            print = Print::plain(ink(WHITE));
            print.rect(Vec2::new(0.0, 0.5), Vec2::new(R, 1.0), second);
            picture(&mut print, line.picture, 0.52, 0.99, wide, &mut rng);
            print.rect(Vec2::new(0.0, 0.47), Vec2::new(R, 0.5), ground);
            tesco(&mut print, Vec2::new(0.05, 0.05), 0.085, wide);
            let used = words(&mut print, 0.05, R - 0.05, 0.19, 0.17, 0.17, wide, ink(0x24_28_38), line.name);
            words(&mut print, 0.08, R - 0.08, 0.215 + used, (0.44 - 0.215 - used).clamp(0.03, 0.06), 0.13, wide, ground * 0.8, flavour);
        }
        Style::Brand => {
            print = Print::plain(ground);
            // a lighter middle, the way print is made to look lit
            print.paint(Vec2::ZERO, Vec2::new(R, 1.0), (ground * 1.6 + 0.03).min(Vec3::ONE), |p| 0.55 * (1.0 - ((p - Vec2::new(0.31, 0.4)) / Vec2::new(0.34, 0.6)).length()).max(0.0));
            picture(&mut print, line.picture, 0.54, 0.97, wide, &mut rng);
            print.round_rect(Vec2::new(0.035, 0.07), Vec2::new(R - 0.035, 0.34), 0.05, second);
            words(&mut print, 0.06, R - 0.06, 0.105, 0.2, 0.24, wide, if second.distance(ground) > 0.25 { ground } else { readable_on(second) }, line.brand);
            let used = words(&mut print, 0.05, R - 0.05, 0.37, 0.1, 0.17, wide, readable_on(ground), line.name);
            words(&mut print, 0.08, R - 0.08, 0.39 + used, 0.055, 0.15, wide, readable_on(ground), flavour);
        }
        Style::Case => {
            print = Print::plain(ink(0xB4_88_56));
            words(&mut print, 0.05, R - 0.05, 0.08, 0.16, 0.2, wide, ground, line.brand);
            words(&mut print, 0.05, R - 0.24, 0.62, 0.12, 0.14, wide, ink(0x3A_2A_1A), line.name);
            print.rect(Vec2::new(R - 0.2, 0.6), Vec2::new(R - 0.04, 0.86), ink(WHITE));
            words(&mut print, R - 0.19, R - 0.05, 0.64, 0.05, 0.16, wide, ink(BLACK), flavour);
            print.rect(Vec2::new(R - 0.18, 0.74), Vec2::new(R - 0.06, 0.82), ink(BLACK));
            words(&mut print, R + 0.03, 0.97, 0.12, 0.14, 0.2, 1.0, ground, line.brand);
        }
        Style::Finest => {
            print = Print::plain(ground);
            picture(&mut print, line.picture, 0.5, 0.95, wide, &mut rng);
            print.rect(Vec2::new(0.03, 0.03), Vec2::new(R - 0.03, 0.036), ink(GOLD));
            print.rect(Vec2::new(0.03, 0.964), Vec2::new(R - 0.03, 0.97), ink(GOLD));
            words(&mut print, 0.07, R - 0.07, 0.075, 0.07, 0.1, wide, ink(GOLD), line.brand);
            let used = words(&mut print, 0.05, R - 0.05, 0.185, 0.17, 0.12, wide, ink(CREAM), line.name);
            words(&mut print, 0.08, R - 0.08, 0.215 + used, 0.055, 0.1, wide, ink(GOLD), flavour);
        }
    }
    if matches!(line.style, Style::Case) {
        // stock over the shelves: tape down the middle, the name in one colour, and a label somebody's stuck on
        for x in [0.0, R] {
            print.rect(Vec2::new(x, 0.44), Vec2::new(x + R, 0.52), ink(0xC2_9A_66));
        }
        return print;
    }
    // the sides: the name again, a panel of small print and a barcode; the top: just the name
    let base = if matches!(line.style, Style::Own) { ink(WHITE) } else { ground };
    print.rect(Vec2::new(R, 0.0), Vec2::ONE, base);
    let text = readable_on(base);
    words(&mut print, R + 0.02, 0.98, 0.03, 0.12, 0.2, 1.0, text, if line.brand.is_empty() { line.name } else { line.brand });
    print.rect(Vec2::new(R + 0.03, 0.2), Vec2::new(0.97, 0.5), ink(WHITE));
    for k in 0..11 {
        let y = 0.22 + 0.024 * k as f32;
        print.rect(Vec2::new(R + 0.045, y), Vec2::new(0.95 - rng.range(0.0, 0.12), y + 0.009), ink(0x80_80_88));
    }
    print.rect(Vec2::new(0.72, 0.53), Vec2::new(0.94, 0.66), ink(WHITE));
    let mut x = 0.735;
    while x < 0.925 {
        let bar = rng.range(0.002, 0.007);
        print.rect(Vec2::new(x, 0.54), Vec2::new(x + bar, 0.64), ink(BLACK));
        x += bar + rng.range(0.003, 0.008);
    }
    words(&mut print, R + 0.03, 0.97, 0.77, 0.16, 0.2, 1.0, text, line.name);
    print
}

/// Tesco's name with its flashes under it, `tall` high from `at`, its top left. Gives how wide it came out.
pub fn tesco(print: &mut Print, at: Vec2, tall: f32, wide: f32) -> f32 {
    super::outside::letters::tesco_print(print, at, tall, wide, ink(TESCO_RED), ink(TESCO_BLUE))
}

fn round_hull(radius: f32, half: f32, neck: Option<(f32, f32)>) -> Shape {
    let ring = |y: f32, r: f32| (0..10).map(move |k| (Vec2::from_angle(k as f32 * 0.6283) * r).extend(0.0)).map(move |p| Vec3::new(p.x, y, p.y));
    let mut points: Vec<Vec3> = ring(-half, radius).collect();
    match neck {
        Some((shoulder, r)) => points.extend(ring(-half + 2.0 * half * shoulder, radius).chain(ring(half, r))),
        None => points.extend(ring(half, radius)),
    }
    Hull::from_points(&points).map_or(Shape::cuboid(Vec3::new(radius, half, radius)), |h| Shape::Hull(Arc::new(h)))
}

/// Draws every pack and gives the context the lot of them to stock shelves with.
pub fn stock(ctx: &mut Context) -> Catalogue {
    let mm = |v: f32| v * 0.0005;
    // how much wider than the print's front each pack's front is for its height
    let wide = |pack: &Pack| {
        let aspect = match *pack {
            Card(w, h, _) | Bag(w, h, _) => w / h,
            Tin(d, h) | Can(d, h) | Roll(d, h) => std::f32::consts::FRAC_PI_2 * d / h,
            Plastic(d, h, s, ..) | Glass(d, h, s, ..) => std::f32::consts::FRAC_PI_2 * d / (h * (s.label[1] - s.label[0])),
            Fruit(..) | Lying(..) => 1.0,
        };
        0.625 / aspect
    };
    let each: Vec<(&Line, &str, u32)> = LINES.iter().flat_map(|line| line.flavours.iter().map(move |&(flavour, color)| (line, flavour, color))).collect();
    let printed = |line: &Line| !matches!(line.pack, Fruit(..) | Lying(..) | Roll(..));
    let prints: Vec<Print> = {
        let mut drawn: Vec<(usize, Print)> = Vec::new();
        std::thread::scope(|scope| {
            let parts = std::thread::available_parallelism().map_or(4, |n| n.get());
            let each = &each;
            let hands: Vec<_> = (0..parts)
                .map(|part| {
                    scope.spawn(move || {
                        (each.iter().enumerate().skip(part).step_by(parts))
                            .filter(|(_, e)| printed(e.0))
                            .map(|(k, &(line, flavour, color))| (k, pack_print(line, flavour, color, wide(&line.pack), k as u64 + 1)))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            for hand in hands {
                drawn.extend(hand.join().unwrap());
            }
        });
        drawn.sort_by_key(|d| d.0);
        drawn.into_iter().map(|d| d.1).collect()
    };
    let mut print = ctx.renderer.add_prints(&prints);
    let mut prices = Vec::new();
    let mut lines: Vec<(Department, Vec<usize>)> = LINES.iter().map(|line| (line.department, Vec::new())).collect();
    let mut which = 0;
    for (k, line) in LINES.iter().enumerate() {
        for (nth, &(flavour, color)) in line.flavours.iter().enumerate() {
            which += 1;
            prices.push(price(line, nth));
            let plastic = |hex: u32, rough: f32| Material::new(ink(hex), rough, 0.0, Surface::Plain);
            let mut glass = false;
            let mut sunk = 0.0;
            let (shape, half, looks): (Shape, Vec3, [MeshData; 3]) = match line.pack {
                Card(w, h, d) => {
                    let half = Vec3::new(mm(w), mm(h), mm(d));
                    (Shape::cuboid(half), half, [Detail::Whole, Detail::Shelved, Detail::Far].map(|detail| carton(half, print, 0.42, detail)))
                }
                Bag(w, h, d) => {
                    let half = Vec3::new(mm(w), mm(h), mm(d));
                    (Shape::cuboid(half * Vec3::new(0.94, 0.94, 0.82)), half, [Detail::Whole, Detail::Shelved, Detail::Far].map(|detail| bag(half, print, 0.28, detail)))
                }
                Tin(d, h) | Can(d, h) => {
                    let (r, half) = (mm(d), mm(h));
                    let draw = if matches!(line.pack, Tin(..)) { tin } else { can };
                    (round_hull(r, half, None), Vec3::new(r, half, r), [Detail::Whole, Detail::Shelved, Detail::Far].map(|detail| draw(r, half, print, detail)))
                }
                Plastic(d, h, form, body, cap) | Glass(d, h, form, body, cap) => {
                    glass = matches!(line.pack, Glass(..));
                    let (r, half) = (mm(d), mm(h));
                    // a mug's own colour is its flavour's
                    let body = if line.department == Home { color } else { body };
                    let (stuff, cap) = (plastic(body, if glass { 0.06 } else { 0.24 }), plastic(cap, 0.35));
                    let shape = round_hull(r, half, Some((form.shoulder, r * form.neck_width)));
                    let centered = match &shape {
                        Shape::Hull(hull) => {
                            sunk = hull.centroid.y;
                            Shape::Hull(Arc::new(hull.centered().0))
                        }
                        _ => shape,
                    };
                    let looks = [Detail::Whole, Detail::Shelved, Detail::Far].map(|detail| {
                        let mut mesh = bottle(r, half, form, stuff, cap, print, detail);
                        mesh.vertices.iter_mut().for_each(|v| v.position[1] -= sunk);
                        mesh
                    });
                    (centered, Vec3::new(r, half, r), looks)
                }
                Roll(d, h) => {
                    let (r, half) = (mm(d), mm(h));
                    (round_hull(r, half, None), Vec3::new(r, half, r), [Detail::Whole, Detail::Shelved, Detail::Far].map(|detail| roll(r, half, plastic(color, 0.3), detail)))
                }
                Fruit(d, long, pear) => {
                    let r = mm(d);
                    let skin = Material::new(ink(color), 0.42, 0.0, Surface::Plain);
                    let half = Vec3::new(r, r * long, r);
                    let shape = if (0.85..1.15).contains(&long) { Shape::sphere(r * long.min(1.0)) } else { round_hull(r * 0.8, r * long * 0.92, None) };
                    (shape, half, [Detail::Whole, Detail::Shelved, Detail::Far].map(|detail| fruit(r, long, pear, skin, detail)))
                }
                Lying(d, long, pear) => {
                    let (r, skin) = (mm(d), Material::new(ink(color), 0.42, 0.0, Surface::Plain));
                    let turned = |detail| {
                        let mut mesh = fruit(r, long, pear, skin, detail);
                        for v in &mut mesh.vertices {
                            let ([x, y, z], [a, b, c]) = (v.position, v.normal);
                            (v.position, v.rest, v.normal) = ([y, -x, z], [y, -x, z], [b, -a, c]);
                        }
                        mesh
                    };
                    (Shape::cuboid(Vec3::new(r * long * 0.92, r * 0.8, r * 0.8)), Vec3::new(r * long, r, r), [Detail::Whole, Detail::Shelved, Detail::Far].map(turned))
                }
            };
            if printed(line) {
                print += 1;
            }
            let mass = line.grams / 1000.0;
            let goods = Goods {
                name: [line.brand, line.name, flavour].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" "),
                shape,
                half,
                foot: half.y + sunk,
                mass,
                looks,
                filling: line.filling,
                // glass dropped a metre and a half on a hard floor breaks (5.4 m/s); card and plastic want about three times that
                bursts_at: mass * if glass { 5.0 } else { 14.0 },
                glass,
                substance: match line.pack {
                    Tin(..) | Can(..) => Substance::Aluminium,
                    Fruit(..) | Lying(..) | Bag(..) | Roll(..) => Substance::Soft,
                    _ => Substance::Plastic,
                },
            };
            lines[k].1.push(ctx.add_goods(goods));
        }
    }
    debug_assert_eq!(which, each.len());
    Catalogue { lines, prices }
}
