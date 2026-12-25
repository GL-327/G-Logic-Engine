//! What people wear, what it's made of and what that takes out of a blade or a blow. How it's cut and hangs is in
//! `drape`. As protection a garment covers whole segments (see `anatomy::SEGMENTS`); where two overlap, it's the
//! thicker that counts.

use crate::build::Sex;
use crate::landmarks::Landmarks;
use glam::Vec3;
use glengine_render::Surface;

/// A cloth or leather and what it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fabric {
    pub color: Vec3,
    /// How far it stands off the skin, m, its own thickness and the air under it.
    pub thickness: f32,
    /// Quilted through in a diamond pattern, as a padded jack is.
    pub quilted: bool,
    /// Momentum (N·s) a blade uses up getting through it.
    pub cut: f32,
    /// Share of a blunt blow's energy its padding soaks up.
    pub padding: f32,
}

impl Fabric {
    /// Undyed linen, a shirt's worth: no real protection.
    pub const LINEN: Fabric = Fabric { color: Vec3::new(0.72, 0.68, 0.58), thickness: 0.004, quilted: false, cut: 1.0, padding: 0.0 };
    /// Fulled wool, dyed russet with madder.
    pub const WOOL: Fabric = Fabric { color: Vec3::new(0.34, 0.13, 0.08), thickness: 0.003, quilted: false, cut: 2.0, padding: 0.05 };
    /// Hard-wearing dark woollen cloth.
    pub const WORSTED: Fabric = Fabric { color: Vec3::new(0.075, 0.08, 0.1), thickness: 0.004, quilted: false, cut: 2.5, padding: 0.05 };
    /// A gambeson: a dozen and more layers of linen quilted together, worn on its own or under mail.
    /// It turns many slashes and takes much of the sting out of a blow.
    pub const GAMBESON: Fabric = Fabric { color: Vec3::new(0.7, 0.64, 0.52), thickness: 0.018, quilted: true, cut: 18.0, padding: 0.45 };
    /// Turnshoe leather.
    pub const LEATHER: Fabric = Fabric { color: Vec3::new(0.22, 0.13, 0.07), thickness: 0.004, quilted: false, cut: 6.0, padding: 0.1 };
    /// Twelve ounce denim (407 g/m²), which is close woven and hard to cut for its weight.
    const DENIM: Fabric = Fabric { color: Vec3::ONE, thickness: 0.003, quilted: false, cut: 4.0, padding: 0.03 };
    /// Lambswool or acrylic, and brushed jersey or fleece: thick and open, which stops nothing.
    const KNIT: Fabric = Fabric { color: Vec3::ONE, thickness: 0.005, quilted: false, cut: 2.0, padding: 0.08 };
    /// Overcoating, 500 g/m² of wool fulled till no thread shows, over a lining.
    const MELTON: Fabric = Fabric { color: Vec3::ONE, thickness: 0.005, quilted: false, cut: 5.0, padding: 0.12 };
    /// Two sheets of nylon with 3 cm of wadding between.
    const WADDED: Fabric = Fabric { color: Vec3::ONE, thickness: 0.012, quilted: false, cut: 3.5, padding: 0.25 };
    /// A ballistic vest: aramid in a nylon cover, with a plate back and front. Half as much again as a gambeson's an
    /// estimate, between a plate, which no hand could drive a blade through, and the straps and seams between.
    const ARMOUR: Fabric = Fabric { color: Vec3::ONE, thickness: 0.018, quilted: false, cut: 27.0, padding: 0.6 };

    /// A plain cloth of `grams` per square meter, any color. Linen is taken as 150 g/m² (a shirting weight), and a
    /// blade has as many threads to get through, and the cloth stands as far off, in proportion to the weight.
    pub const fn by_weight(color: Vec3, grams: f32) -> Fabric {
        let linens = grams / 150.0;
        Fabric { color, thickness: 0.004 * linens, quilted: false, cut: linens, padding: 0.0 }
    }
}

/// How much room a garment is cut with, which is the girth it has over the body's: from skin-tight to hanging.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fit {
    Close,
    Fitted,
    Loose,
}

impl Fit {
    pub const ALL: [Fit; 3] = [Fit::Close, Fit::Fitted, Fit::Loose];

    /// Girth added at the chest or bust, the waist and the hips, cm: the middle of each fit's range in RESEARCH.md
    /// (Builds, 9), where waist and hip are interpolated, since no source gave them for every fit.
    const EASE: [[f32; 3]; 3] = [[3.5, 2.0, 3.0], [9.0, 4.0, 6.5], [17.5, 12.5, 15.0]];

    /// How far cloth with this fit stands off the body at height `y`, m. A girth grows by 2π times a standoff, so it's
    /// the ease over 2π. Sleeves take the chest's ease.
    pub(crate) fn standoff(self, marks: &Landmarks, y: f32, sleeve: bool) -> f32 {
        let [chest, waist, hip] = Self::EASE[self as usize];
        let ease = if sleeve || y >= marks.bust {
            chest
        } else if y >= marks.waist {
            waist + (chest - waist) * (y - marks.waist) / (marks.bust - marks.waist)
        } else if y >= marks.hip {
            hip + (waist - hip) * (y - marks.hip) / (marks.waist - marks.hip)
        } else {
            hip
        };
        ease * 0.01 / std::f32::consts::TAU
    }
}


/// How a garment is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cut {
    /// Long-sleeved, down over the hips, with room in it.
    Shirt,
    Trousers,
    /// Padded, to mid-thigh, with sleeves to the elbow.
    Jack,
    /// Tight, waist to ankle.
    Hose,
    Shoes,
    /// Men's: a waistband, legs cut in at the groin.
    Briefs,
    /// Men's: a waistband and short legs.
    Boxers,
    /// Women's: low at the waist, cut high at the leg.
    Knickers,
    /// A band round the ribs, cups in front and straps over the shoulders.
    Bra,
    /// Short-sleeved jersey to the hips.
    TShirt,
    /// Women's: light cloth, a deeper neck, sleeves to mid-forearm, to the hips.
    Blouse,
    /// Women's: from the waist to just above the knee, round both legs as one.
    Skirt,
    /// Women's: from the shoulders, with no sleeves, to just above the knee.
    Dress,
    /// Ankle socks.
    Socks,
    Jeans,
    /// Stretch, waist to ankle.
    Leggings,
    /// Knitted, crew-necked, ribbed at the wrists and hips.
    Jumper,
    /// Brushed jersey, with a hood lying down the back and a pocket across the front.
    Hoodie,
    /// Zipped, with a collar that stands up.
    Fleece,
    /// Padded and zipped, over the hips.
    Coat,
    /// Wool, to mid-thigh, buttoned, with lapels.
    Overcoat,
    /// Short-sleeved, with a soft collar and three buttons.
    Polo,
    /// The polo Tesco's staff wear, piped in red.
    Uniform,
    /// What armed police wear over their shirts: plates, pouches and "POLICE" back and front.
    Vest,
    /// Tied behind, from the chest to the knee.
    Apron,
    Trainers,
    /// Laced, to over the ankle.
    Boots,
}

impl Cut {
    pub const ALL: [Cut; 27] = [
        Cut::Shirt,
        Cut::Trousers,
        Cut::Jack,
        Cut::Hose,
        Cut::Shoes,
        Cut::Briefs,
        Cut::Boxers,
        Cut::Knickers,
        Cut::Bra,
        Cut::TShirt,
        Cut::Blouse,
        Cut::Skirt,
        Cut::Dress,
        Cut::Socks,
        Cut::Jeans,
        Cut::Leggings,
        Cut::Jumper,
        Cut::Hoodie,
        Cut::Fleece,
        Cut::Coat,
        Cut::Overcoat,
        Cut::Polo,
        Cut::Uniform,
        Cut::Vest,
        Cut::Apron,
        Cut::Trainers,
        Cut::Boots,
    ];

    /// What to call it in a list.
    pub fn name(self) -> &'static str {
        match self {
            Cut::Shirt => "shirt",
            Cut::Trousers => "trousers",
            Cut::Jack => "jack",
            Cut::Hose => "hose",
            Cut::Shoes => "shoes",
            Cut::Briefs => "briefs",
            Cut::Boxers => "boxers",
            Cut::Knickers => "knickers",
            Cut::Bra => "bra",
            Cut::TShirt => "t-shirt",
            Cut::Blouse => "blouse",
            Cut::Skirt => "skirt",
            Cut::Dress => "dress",
            Cut::Socks => "socks",
            Cut::Jeans => "jeans",
            Cut::Leggings => "leggings",
            Cut::Jumper => "jumper",
            Cut::Hoodie => "hoodie",
            Cut::Fleece => "fleece",
            Cut::Coat => "padded coat",
            Cut::Overcoat => "wool coat",
            Cut::Polo => "polo",
            Cut::Uniform => "staff polo",
            Cut::Vest => "police vest",
            Cut::Apron => "apron",
            Cut::Trainers => "trainers",
            Cut::Boots => "boots",
        }
    }

    /// Whose it is, if it's one sex's.
    pub fn sex(self) -> Option<Sex> {
        match self {
            Cut::Briefs | Cut::Boxers => Some(Sex::Male),
            Cut::Knickers | Cut::Bra | Cut::Blouse | Cut::Skirt | Cut::Dress => Some(Sex::Female),
            _ => None,
        }
    }

    /// The fit it's made in when it can't be had in any other: what's meant to follow the body is close.
    fn only_fit(self) -> Option<Fit> {
        match self {
            Cut::Hose | Cut::Leggings | Cut::Shoes | Cut::Trainers | Cut::Boots | Cut::Briefs | Cut::Boxers | Cut::Knickers | Cut::Bra | Cut::Socks => Some(Fit::Close),
            Cut::Vest | Cut::Apron => Some(Fit::Fitted),
            _ => None,
        }
    }

    /// Where it goes among what's worn: a garment lies over the ones put on before it that are of a lower layer, and
    /// beside those of its own or a higher one, so a list of clothes that was never in order is cut as it always was.
    pub(crate) fn layer(self) -> u8 {
        match self {
            Cut::Briefs | Cut::Boxers | Cut::Knickers | Cut::Bra | Cut::Socks => 0,
            Cut::Shoes | Cut::Trainers | Cut::Boots => 1,
            Cut::Trousers | Cut::Jeans | Cut::Leggings | Cut::Hose | Cut::Skirt => 2,
            Cut::TShirt => 3,
            Cut::Shirt | Cut::Blouse | Cut::Polo | Cut::Uniform | Cut::Dress => 4,
            Cut::Jumper | Cut::Hoodie | Cut::Fleece | Cut::Jack => 5,
            Cut::Coat | Cut::Overcoat | Cut::Vest | Cut::Apron => 6,
        }
    }

    /// The segments (see `anatomy::SEGMENTS`) it covers whole.
    fn protects(self) -> &'static [usize] {
        match self {
            Cut::Shirt => &[0, 1, 2, 7, 8, 13, 14],
            Cut::Jumper | Cut::Hoodie | Cut::Fleece | Cut::Coat => &[0, 1, 2, 7, 8, 13, 14],
            Cut::Overcoat => &[0, 1, 2, 4, 7, 8, 10, 13, 14],
            Cut::Trousers | Cut::Jeans | Cut::Leggings | Cut::Hose => &[0, 4, 5, 10, 11],
            Cut::Jack => &[0, 1, 2, 4, 7, 10, 13],
            Cut::Shoes | Cut::Trainers | Cut::Boots | Cut::Socks => &[6, 12],
            Cut::Briefs | Cut::Knickers => &[0],
            Cut::Boxers | Cut::Skirt => &[0, 4, 10],
            Cut::Bra => &[2],
            Cut::TShirt | Cut::Polo | Cut::Uniform => &[0, 1, 2, 7, 13],
            Cut::Vest => &[1, 2],
            Cut::Apron => &[],
            Cut::Blouse => &[0, 1, 2, 7, 13],
            Cut::Dress => &[0, 1, 2, 4, 10],
        }
    }

    /// What it's made of, in `color`. Weights are from RESEARCH.md (Builds, 9): jersey 150 g/m², shirt cotton 120, light
    /// dress cloth 100, underwear knit 180. The first five keep the fabrics they were made in.
    fn fabric(self, color: Vec3) -> Fabric {
        let own = |fabric: Fabric| Fabric { color, ..fabric };
        match self {
            Cut::Shirt => own(Fabric::LINEN),
            Cut::Trousers => own(Fabric::WORSTED),
            Cut::Jack => own(Fabric::GAMBESON),
            Cut::Hose => own(Fabric::WOOL),
            Cut::Shoes | Cut::Trainers | Cut::Boots => own(Fabric::LEATHER),
            Cut::Jeans => own(Fabric::DENIM),
            Cut::Jumper | Cut::Hoodie | Cut::Fleece => own(Fabric::KNIT),
            Cut::Coat => own(Fabric::WADDED),
            Cut::Overcoat => own(Fabric::MELTON),
            Cut::Vest => own(Fabric::ARMOUR),
            Cut::Leggings => Fabric::by_weight(color, 220.0),
            Cut::Polo | Cut::Uniform | Cut::Apron => Fabric::by_weight(color, 200.0),
            Cut::Briefs | Cut::Boxers | Cut::Knickers | Cut::Bra | Cut::Socks => Fabric::by_weight(color, 180.0),
            Cut::TShirt => Fabric::by_weight(color, 150.0),
            Cut::Blouse => Fabric::by_weight(color, 120.0),
            Cut::Skirt | Cut::Dress => Fabric::by_weight(color, 100.0),
        }
    }

    /// What it's drawn as: its cloth and how it's made up.
    pub(crate) fn surface(self) -> Surface {
        match self {
            Cut::Shirt | Cut::Blouse => Surface::Shirting,
            Cut::TShirt => Surface::Jersey,
            Cut::Polo => Surface::Pique,
            Cut::Uniform => Surface::Livery,
            Cut::Jumper => Surface::Knit,
            Cut::Hoodie => Surface::Sweat,
            Cut::Fleece => Surface::Fleece,
            Cut::Coat => Surface::Puffer,
            Cut::Overcoat => Surface::Melton,
            Cut::Jack => Surface::Quilted,
            Cut::Vest => Surface::Webbing,
            Cut::Jeans => Surface::Denim,
            Cut::Trousers => Surface::Tailored,
            Cut::Skirt | Cut::Dress | Cut::Apron => Surface::Crepe,
            Cut::Hose | Cut::Leggings | Cut::Briefs | Cut::Boxers | Cut::Knickers | Cut::Bra | Cut::Socks => Surface::Stretch,
            Cut::Shoes | Cut::Boots => Surface::Leather,
            Cut::Trainers => Surface::Trainer,
        }
    }
}

/// A garment: a fabric, its cut and fit and the segments it protects.
#[derive(Clone, Copy, Debug)]
pub struct Garment {
    pub cut: Cut,
    pub fabric: Fabric,
    pub covers: &'static [usize],
    pub fit: Fit,
}

impl Garment {
    /// A `cut` in `color`, as close to `fit` as it comes: underwear, hose, socks and shoes are only made close.
    pub fn new(cut: Cut, color: Vec3, fit: Fit) -> Garment {
        Garment { cut, fabric: cut.fabric(color), covers: cut.protects(), fit: cut.only_fit().unwrap_or(fit) }
    }

    /// Whether it swings by itself.
    pub(crate) fn loose(&self) -> bool {
        self.cut.loose(self.fit)
    }
}

/// A long-sleeved linen shirt down over the hips.
pub const SHIRT: Garment = Garment { cut: Cut::Shirt, fabric: Fabric::LINEN, covers: &[0, 1, 2, 7, 8, 13, 14], fit: Fit::Fitted };
/// Wool hose, waist to ankle.
pub const HOSE: Garment = Garment { cut: Cut::Hose, fabric: Fabric::WOOL, covers: &[0, 4, 5, 10, 11], fit: Fit::Close };
/// Plain wool trousers.
pub const TROUSERS: Garment = Garment { cut: Cut::Trousers, fabric: Fabric::WORSTED, covers: &[0, 4, 5, 10, 11], fit: Fit::Close };
/// A padded jack over the body and upper arms, down to mid-thigh.
pub const GAMBESON: Garment = Garment { cut: Cut::Jack, fabric: Fabric::GAMBESON, covers: &[0, 1, 2, 4, 7, 10, 13], fit: Fit::Loose };
pub const SHOES: Garment = Garment { cut: Cut::Shoes, fabric: Fabric::LEATHER, covers: &[6, 12], fit: Fit::Close };

/// The outermost of `garments` over `segment`.
pub(crate) fn outermost(garments: &[Garment], segment: usize) -> Option<Fabric> {
    garments.iter().filter(|g| g.covers.contains(&segment)).map(|g| g.fabric).max_by(|a, b| a.thickness.total_cmp(&b.thickness))
}
