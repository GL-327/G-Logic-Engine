//! Where everything is inside a person. Positions and sizes are for a lean 1.75 m adult man standing
//! straight, in the frame `human::skeleton` uses: feet at the origin, facing +Z, his left towards
//! +X. Organs sit at their usual vertebral levels (the heart's apex at the fifth intercostal space,
//! the kidneys from T12 to L3, the aorta splitting at L4) and are sized from adult anatomy tables.

use crate::build::{Build, Sex};
use crate::hand::{FINGERS, THUMB, TOES};
use glam::{Quat, Vec2, Vec3};
use glengine_render::{Anatomy, Form, Tissue};

/// A blood vessel big enough to matter when it's cut.
pub(crate) struct Vessel {
    /// Its centerline, starting from the end nearer the heart.
    pub(crate) path: Vec<Vec3>,
    pub(crate) radius: f32,
    /// Arteries spurt with the heartbeat; veins pour.
    pub(crate) arterial: bool,
    pub(crate) structure: usize,
}

/// A part of the body that can be hurt on its own. Every bone, organ, vessel, nerve, tendon and
/// muscle group has one, so whatever happens to it can be told apart and kept (see `Injury`).
#[derive(Clone, Debug)]
pub struct Structure {
    pub name: String,
    pub kind: Kind,
    /// What losing it does to the rest of the body.
    pub(crate) role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Skin,
    Bone,
    Cartilage,
    Joint,
    Organ,
    Artery,
    Vein,
    Nerve,
    Tendon,
    Muscle,
    Airway,
    Other,
}

/// What a structure does for the body beyond itself, for those whose loss changes what a person
/// can do. Sided ones carry 1 for the left, -1 for the right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Role {
    None,
    Brain,
    Brainstem,
    Heart,
    /// The aorta, venae cavae and pulmonary trunk: cut, the circulation fails.
    GreatVessel,
    Windpipe,
    Lung(f32),
    /// The spinal cord at a level counted down from C1 = 1: C8 doesn't exist as a vertebra, so T1
    /// is 8 and L1 is 20. Lower than that are the nerve roots.
    Cord(u8),
    Sciatic(f32),
    Femoral(f32),
    Peroneal(f32),
    Tibial(f32),
    Radial(f32),
    Median(f32),
    Ulnar(f32),
    Axillary(f32),
    Achilles(f32),
    /// The quadriceps or patellar tendon: either way the knee can't be straightened.
    Quadriceps(f32),
    Skull,
    Rib,
    Pelvis,
    Femur(f32),
    Tibia(f32),
    Humerus(f32),
    Forearm(f32),
    Hand(f32),
    Finger(f32),
}

/// Everything inside a person and the names it goes by.
pub(crate) struct Insides {
    pub(crate) anatomy: Anatomy,
    pub(crate) vessels: Vec<Vessel>,
    pub(crate) structures: Vec<Structure>,
    /// The structure each of `anatomy.parts` belongs to.
    pub(crate) owners: Vec<usize>,
    /// Forms of the outline whose skin and flesh go with one piece of the body whatever the skeleton's outlines say:
    /// the genitals hang below the pelvis's outline and in among the thighs', and a breast goes with the ribs under
    /// it, not partly with the belly.
    pub(crate) pinned: Vec<(Form, usize)>,
}

const SIDES: [f32; 2] = [1.0, -1.0];

fn sided_name(side: f32, name: &str) -> String {
    format!("{} {name}", if side > 0.0 { "left" } else { "right" })
}

/// The outside, the insides, the vessels worth bleeding from, and the name of every part, for `build`.
pub(crate) fn human(build: &Build) -> Insides {
    let mut b = Builder { build: *build, ..Builder::default() };
    outline(&mut b);
    head(&mut b);
    neck(&mut b);
    spine(&mut b);
    chest_wall(&mut b);
    hips(&mut b);
    viscera(&mut b);
    legs(&mut b);
    arms(&mut b);
    muscles_and_joints(&mut b);
    sexed(&mut b);
    b.finish()
}

/// The structures only some builds have a shape for. Every build lists them all, after all the rest and in this
/// order, so a structure's number names the same thing in everyone (see `Builder::finish`).
const SEXED: [(Kind, &str); 29] = [
    (Kind::Organ, "left breast"),
    (Kind::Organ, "right breast"),
    (Kind::Organ, "uterus"),
    (Kind::Organ, "left ovary"),
    (Kind::Organ, "right ovary"),
    (Kind::Organ, "left uterine tube"),
    (Kind::Organ, "right uterine tube"),
    (Kind::Organ, "vagina"),
    (Kind::Organ, "clitoris"),
    (Kind::Organ, "left vestibular bulb"),
    (Kind::Organ, "right vestibular bulb"),
    (Kind::Artery, "left uterine artery"),
    (Kind::Artery, "right uterine artery"),
    (Kind::Organ, "urethra"),
    (Kind::Organ, "penis"),
    (Kind::Organ, "left testis"),
    (Kind::Organ, "right testis"),
    (Kind::Other, "scrotum"),
    (Kind::Other, "left vas deferens"),
    (Kind::Other, "right vas deferens"),
    (Kind::Artery, "left testicular artery"),
    (Kind::Artery, "right testicular artery"),
    (Kind::Vein, "left pampiniform plexus"),
    (Kind::Vein, "right pampiniform plexus"),
    (Kind::Artery, "left internal pudendal artery"),
    (Kind::Artery, "right internal pudendal artery"),
    (Kind::Artery, "left dorsal artery of the penis"),
    (Kind::Artery, "right dorsal artery of the penis"),
    (Kind::Vein, "deep dorsal vein of the penis"),
];

/// Where on the body a form of the skin is, for what a build changes there (see `shaped`). `None` is what no build
/// changes: bone close under the skin (a knee, an ankle, the skull) and what's too fine to matter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Region {
    #[default]
    None,
    Face,
    Neck,
    Shoulder,
    Chest,
    Breast,
    Back,
    Waist,
    Belly,
    Hips,
    Buttock,
    /// The pad of fat over a woman's pubic bone, and the outer lips of the vulva that run back from it.
    Mons,
    /// What has no fat under its skin: the penis and the scrotum.
    Bare,
    Thigh,
    Knee,
    Calf,
    UpperArm,
    Forearm,
    Hand,
}

#[derive(Default)]
struct Builder {
    anatomy: Anatomy,
    vessels: Vec<Vessel>,
    structures: Vec<Structure>,
    owners: Vec<usize>,
    /// The structure parts are being added to.
    naming: usize,
    build: Build,
    /// Where the skin's forms being added are, and whether they're muscle.
    region: (Region, bool),
    /// The piece of the body the skin's forms being added go with, if it isn't the one their place says.
    pin: Option<usize>,
    pinned: Vec<(Form, usize)>,
}

impl Builder {
    fn skin(&mut self, form: Form, blend: f32) {
        let form = shaped(&self.build, self.region, form);
        self.anatomy.outline.push((form, blend));
        self.anatomy.fat.push(extra_fat(&self.build, self.region.0));
        if let Some(segment) = self.pin {
            self.pinned.push((form, segment));
        }
    }

    /// The skin's forms added from here on are muscle in `region`, swelling with the build's muscle.
    fn muscle(&mut self, region: Region) {
        self.region = (region, true);
    }

    /// The skin's forms added from here on are in `region` and aren't muscle.
    fn over(&mut self, region: Region) {
        self.region = (region, false);
    }

    /// The insides, with `SEXED` moved after everything else and listed whether this build has them or not.
    fn finish(mut self) -> Insides {
        let sexed = |name: &str| SEXED.iter().any(|(_, n)| *n == name);
        let mut order: Vec<usize> = (0..self.structures.len()).filter(|&i| !sexed(&self.structures[i].name)).collect();
        for (kind, name) in SEXED {
            let at = self.structures.iter().position(|s| s.name == name).unwrap_or_else(|| {
                self.structures.push(Structure { name: name.into(), kind, role: Role::None });
                self.structures.len() - 1
            });
            order.push(at);
        }
        let mut renumbered = vec![0; order.len()];
        for (new, &old) in order.iter().enumerate() {
            renumbered[old] = new;
        }
        let mut old: Vec<Option<Structure>> = self.structures.into_iter().map(Some).collect();
        let structures = order.iter().map(|&i| old[i].take().unwrap()).collect();
        let owners = self.owners.iter().map(|&o| renumbered[o]).collect();
        for vessel in &mut self.vessels {
            vessel.structure = renumbered[vessel.structure];
        }
        if self.anatomy.fat.iter().all(|&fat| fat == 0.0) {
            self.anatomy.fat.clear();
        }
        Insides { anatomy: self.anatomy, vessels: self.vessels, structures, owners, pinned: self.pinned }
    }

    /// Parts added from here on belong to the structure called `name`, made if it's new.
    fn name(&mut self, kind: Kind, name: impl Into<String>) {
        let name = name.into();
        self.naming = match self.structures.iter().position(|s| s.name == name) {
            Some(i) => i,
            None => {
                self.structures.push(Structure { name, kind, role: Role::None });
                self.structures.len() - 1
            }
        };
    }

    fn role(&mut self, role: Role) {
        self.structures[self.naming].role = role;
    }

    fn part(&mut self, form: Form, tissue: Tissue) {
        self.anatomy.parts.push((squeezed(&self.build, form), tissue));
        self.owners.push(self.naming);
    }

    fn tube(&mut self, path: &[Vec3], radius: f32, tissue: Tissue) {
        for pair in path.windows(2) {
            self.part(Form::capsule(pair[0], pair[1], radius), tissue);
        }
    }

    /// The blood first and then the wall round it, so the wall is what's left. An artery's wall is
    /// about a fifth of its radius, a vein's much thinner.
    fn vessel(&mut self, name: impl Into<String>, path: &[Vec3], radius: f32, arterial: bool) {
        self.name(if arterial { Kind::Artery } else { Kind::Vein }, name);
        let (blood, wall, lumen) = if arterial { (Tissue::ArterialBlood, Tissue::Artery, 0.8) } else { (Tissue::Blood, Tissue::Vein, 0.9) };
        self.tube(path, radius * lumen, blood);
        self.tube(path, radius, wall);
        let path = path.iter().map(|p| *p * v(squeeze(&self.build, *p), 1.0, 1.0)).collect();
        self.vessels.push(Vessel { path, radius, arterial, structure: self.naming });
    }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A path on one side of the body, `side` 1 for the left and -1 for the right.
fn sided(side: f32, points: &[(f32, f32, f32)]) -> Vec<Vec3> {
    points.iter().map(|&(x, y, z)| v(x * side, y, z)).collect()
}

/// How much rounder each muscle is at each step of muscle than at the second. ANSUR II's flexed biceps is 0.85 of
/// its middle at the 5th percentile and 1.17 at the 95th, and bodybuilders' arms are another fifth up on the middle
/// (de Moraes et al. 2019; RESEARCH.md, Builds). Those girths take in bone, fat and skin too, so how much of each
/// step is the muscle's own is an estimate.
const MUSCLE_SCALE: [f32; 4] = [0.88, 1.0, 1.12, 1.25];

/// `form` as `build` has it in `region`: a muscle scaled about itself for sex and muscle, then anything grown by the
/// fat the build carries there. An ellipsoid grows a third as much along its height: fat thickens a body round,
/// it doesn't lengthen it. Face, neck, shoulders, forearms, knees, hands and the mons are estimates, and so is the
/// leanest step of the face, neck, back and belly: a lean face and neck keep the skin as close over bone and airway
/// as it always is, and a lean belly or back still has its half centimeter.
fn shaped(build: &Build, (region, muscle): (Region, bool), form: Form) -> Form {
    let mut scale = 1.0;
    if muscle {
        scale = sex_scale(build.sex, region);
        let trained = MUSCLE_SCALE[build.muscle.min(Build::MUSCLE_STEPS - 1) as usize];
        scale *= match region {
            // a bodybuilder's fingers and face are no bigger, and the bulk of his neck is the trapezius, counted in the
            // back
            Region::Hand | Region::Face | Region::Neck => 1.0,
            // the wall of the belly is sheets of muscle a centimeter or so thick, which training thickens far less
            // than it does the limbs' and shoulders' bellies (an estimate: half as much)
            Region::Waist | Region::Belly => 1.0 + 0.5 * (trained - 1.0),
            _ => trained,
        };
    }
    let grow = fat_growth(region, build.fat);
    if scale == 1.0 && grow == 0.0 {
        return form;
    }
    match form {
        Form::Cone { a, b, ra, rb } => Form::Cone { a, b, ra: ra * scale + grow, rb: rb * scale + grow },
        Form::Ellipsoid { center, radii, rotation } => Form::Ellipsoid { center, radii: radii * scale + v(grow, grow / 3.0, grow), rotation },
    }
}

/// How round a woman's muscles in a region are against a man's of her height. A woman who's chosen nothing else is
/// drawn as a slim young woman's figure, the one the user gave: her arms, neck and shoulders slimmer than ANSUR II's
/// average soldier's over stature (whose upper arm is 0.92 of a man's, forearm 0.915, neck 0.89), her buttocks and
/// calves fuller, the calves as broad as that figure's, 0.065 of her height. Fat and muscle steps make her heavier or
/// stronger from there.
fn sex_scale(sex: Sex, region: Region) -> f32 {
    if sex == Sex::Male {
        return 1.0;
    }
    match region {
        Region::Neck => 0.85,
        Region::Shoulder => 0.75,
        Region::UpperArm => 0.8,
        Region::Forearm => 0.82,
        Region::Hand => 0.9,
        Region::Chest => 0.8,
        Region::Back => 0.88,
        Region::Waist => 0.9,
        Region::Belly => 0.9,
        Region::Buttock => 1.12,
        Region::Thigh => 1.0,
        Region::Calf => 1.2,
        _ => 1.0,
    }
}

/// How much further out the skin of a region stands at each step of fat than at the second, m: the change in ANSUR
/// II's girths from one band of body mass index to the next, as a radius (RESEARCH.md, Builds), the waist's depth
/// put mostly in front where the belly takes it. The leanest step takes off only fat there is to lose: the man drawn
/// here carries 13 mm on his trunk and 5 to 8 on his limbs (`fat_depth`). Face, neck, shoulders, forearms, knees,
/// hands and the mons are estimates.
fn fat_growth(region: Region, step: u8) -> f32 {
    let steps = match region {
        Region::Face => [0.0, 0.0, 0.002, 0.004, 0.006],
        Region::Neck => [0.0, 0.0, 0.004, 0.008, 0.012],
        Region::Shoulder => [-0.001, 0.0, 0.005, 0.01, 0.015],
        Region::Chest => [-0.006, 0.0, 0.014, 0.028, 0.04],
        Region::Back => [-0.002, 0.0, 0.0095, 0.02, 0.031],
        Region::Waist => [-0.008, 0.0, 0.0165, 0.0325, 0.05],
        Region::Belly => [-0.005, 0.0, 0.022, 0.048, 0.074],
        Region::Hips => [-0.006, 0.0, 0.011, 0.022, 0.037],
        Region::Buttock => [-0.008, 0.0, 0.0125, 0.0245, 0.039],
        Region::Mons => [-0.002, 0.0, 0.004, 0.008, 0.012],
        Region::Thigh => [-0.004, 0.0, 0.0097, 0.0185, 0.029],
        Region::Knee => [-0.001, 0.0, 0.003, 0.006, 0.009],
        Region::Calf => [-0.001, 0.0, 0.004, 0.0083, 0.013],
        Region::UpperArm => [-0.001, 0.0, 0.005, 0.0105, 0.015],
        Region::Forearm => [-0.0005, 0.0, 0.0025, 0.005, 0.0075],
        Region::Hand => [0.0, 0.0, 0.001, 0.002, 0.003],
        Region::None | Region::Breast | Region::Bare => return 0.0,
    };
    steps[step.min(Build::FAT_STEPS - 1) as usize]
}

/// How much more fat there is under the skin of a region than the lean man `fat_depth` describes, m. A woman carries
/// more by ultrasound at a normal body mass index (Annunziata et al. 2025: 15.5 mm on the thigh against a man's 6.3,
/// 17.5 on the abdomen against 12.3, 10.8 at the hip, 14.5 over the triceps); elsewhere her figures are estimates.
/// Whatever a fat step adds to the outline is fat. A breast is fat but for its gland, so it carries its own depth.
fn extra_fat(build: &Build, region: Region) -> f32 {
    let female = build.sex == Sex::Female;
    let hers = match region {
        _ if !female => 0.0,
        Region::Face | Region::Shoulder | Region::Back | Region::Knee => 0.002,
        Region::Neck => 0.001,
        Region::Waist | Region::Calf | Region::Forearm => 0.003,
        Region::Belly => 0.005,
        Region::Hips => 0.006,
        Region::Buttock => 0.007,
        Region::UpperArm => 0.008,
        Region::Thigh => 0.009,
        _ => 0.0,
    };
    match region {
        Region::Bare => -0.013,
        // a woman's mons is a pad of fat a couple of centimeters thick
        Region::Mons => 0.012 + fat_growth(region, build.fat),
        Region::Breast => 0.04 * breast_size(build).cbrt(),
        _ => hers + fat_growth(region, build.fat),
    }
}

/// Where a woman's nipples and the folds under her breasts are, m up from the floor in the template frame; nothing for
/// a man.
pub(crate) fn bust(build: &Build) -> Option<(f32, f32)> {
    (build.sex == Sex::Female).then(|| {
        let (center, radii, turn) = breast(build, 1.0);
        ((center + turn * Vec3::Z * radii.z).y, center.y - radii.y * 0.9)
    })
}

/// How much further out than the man's the build's hips and seat stand, sideways and behind, m.
pub(crate) fn seat_growth(build: &Build) -> (f32, f32) {
    (fat_growth(Region::Hips, build.fat), fat_growth(Region::Buttock, build.fat))
}

/// How much narrower a woman's insides are than a man's at `p`: her waist is drawn in (see `outline`), so what's inside
/// it, the bowel, kidneys, lower ribs and back muscles, is drawn in with it, most at the waist and not at all at the
/// chest or below her hips, nor in her arms, which hang beside it. At most by 22%, where her outline is about 28%
/// narrower than a man's: the rest is the muscle and fat of her flanks, thinner than his but still there.
fn squeeze(build: &Build, p: Vec3) -> f32 {
    if build.sex == Sex::Male {
        return 1.0;
    }
    let rise = |from: f32, to: f32, at: f32| {
        let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    1.0 - 0.22 * rise(0.95, 1.03, p.y) * (1.0 - rise(1.15, 1.3, p.y)) * (1.0 - rise(0.13, 0.16, p.x.abs()))
}

/// `form` with its distance across taken in by `squeeze` where it lies.
fn squeezed(build: &Build, form: Form) -> Form {
    match form {
        Form::Cone { a, b, ra, rb } => Form::Cone { a: a * v(squeeze(build, a), 1.0, 1.0), b: b * v(squeeze(build, b), 1.0, 1.0), ra, rb },
        Form::Ellipsoid { center, radii, rotation } => {
            let s = squeeze(build, center);
            Form::Ellipsoid { center: center * v(s, 1.0, 1.0), radii: radii * v(s, 1.0, 1.0), rotation }
        }
    }
}

/// A breast's volume against the 550 mL it is at a normal body mass index, by the build's fat. Volume rises with
/// body mass index (Nayeem et al. 2014 found correlations of 0.6 to 0.8); the steps are estimates.
fn breast_size(build: &Build) -> f32 {
    [0.6, 1.0, 1.4, 1.85, 2.3][build.fat.min(Build::FAT_STEPS - 1) as usize]
}

/// Where a woman's breast on `side` is: its middle, its radii and which way it points. About 550 mL each at a normal
/// body mass index: of the two MRI figures (561 mL in British women, 270 in Asian women; RESEARCH.md, Breasts) the
/// nearer to the full bust of the figure the user gave. 14 cm across, pointing a little out, the nipple at about 0.72
/// of her height and 18.5 cm from the other at 1.63 m. This is the upper part, which slopes off the chest above the
/// nipple; the lower part is fuller (see `outline`). A bigger one hangs lower and stands further off the chest.
fn breast(build: &Build, side: f32) -> (Vec3, Vec3, Quat) {
    let k = breast_size(build).cbrt();
    let radii = v(0.068, 0.054, 0.048) * k;
    let center = v(side * 0.087, 1.27 - 0.03 * (k - 1.0), 0.082 + 0.6 * (radii.z - 0.044));
    (center, radii, Quat::from_rotation_y(side * 0.22))
}

/// The penis hanging soft: where its shaft leaves the body and where the shaft ends at the glans. 9.2 cm long from
/// the body and 2.96 cm across on average (Veale et al. 2015, 10,704 men; RESEARCH.md, External genitalia), down
/// and a little forward over the scrotum.
const SHAFT: (Vec3, Vec3) = (Vec3::new(0.0, 0.882, 0.077), Vec3::new(0.0, 0.806, 0.096));
const SHAFT_RADIUS: f32 = 0.0148;

/// Each testis in the scrotum, left then right, the left hanging lower: middle and radii. 4.4 by 2.9 by 2.7 cm
/// (an estimate scaled from one measured testis to the 24 mL average; RESEARCH.md, External genitalia), with 6 or
/// 7 mm of the scrotum's layers round it.
/// Each outer lip of the vulva, the left one, from under the front of the mons, where the cleft between them begins,
/// down and back to the perineum.
const LABIUM: [(f32, f32, f32); 5] = [(0.0108, 0.892, 0.07), (0.0108, 0.874, 0.06), (0.0103, 0.862, 0.036), (0.0097, 0.858, 0.012), (0.008, 0.86, -0.005)];

/// How much darker the skin at `p` (standing frame) is than the rest of the skin of someone of `build`, 0 to 1: the
/// areola round each nipple, about 4 cm across on a woman and 2.5 on a man, and the skin of the genitals, which carry
/// more melanin than the skin round them.
pub(crate) fn pigment(build: &Build, p: Vec3) -> f32 {
    let fade = |d: f32, inner: f32, outer: f32| ((outer - d) / (outer - inner)).clamp(0.0, 1.0);
    let mut dark = 0.0f32;
    if build.sex == Sex::Female {
        for s in SIDES {
            let (center, radii, turn) = breast(build, s);
            dark = dark.max(fade(p.distance(center + turn * Vec3::Z * radii.z), 0.016, 0.021));
        }
    } else if p.z > 0.06 {
        // over the lower edge of the chest muscle, at the fourth space between the ribs
        dark = fade(Vec2::new(p.x.abs() - 0.097, p.y - 1.29).length(), 0.011, 0.0145);
    }
    if build.genitals {
        let near = |form: Form| fade(form.distance(p), 0.002, 0.006);
        if build.sex == Sex::Male {
            dark = dark.max(0.5 * near(Form::capsule(SHAFT.0, SHAFT.1, SHAFT_RADIUS)));
            for (middle, radii) in TESTES {
                dark = dark.max(0.6 * near(Form::ellipsoid(middle, radii + Vec3::splat(SCROTUM))));
            }
        } else {
            for s in SIDES {
                for pair in sided(s, &LABIUM).windows(2) {
                    dark = dark.max(0.45 * near(Form::capsule(pair[0], pair[1], 0.011)));
                }
            }
        }
    }
    dark
}

const TESTES: [(Vec3, Vec3); 2] = [(Vec3::new(0.017, 0.832, 0.054), Vec3::new(0.0145, 0.022, 0.0135)), (Vec3::new(-0.017, 0.842, 0.056), Vec3::new(0.0145, 0.022, 0.0135))];
const SCROTUM: f32 = 0.0068;

/// The outside of the head: 152 mm across, 195 from brow to back, 140 across the cheekbones and 112 at the corners of the
/// jaw, about the middle of the range for grown men. `Likeness` puts the creases in.
fn head_outline(b: &mut Builder) {
    // A woman's brow ridge hardly stands out, her jaw is narrower at its corners and her chin smaller, her nose a
    // little smaller and her lips a little fuller: estimates, with nothing measured for them in RESEARCH.md.
    let female = b.build.sex == Sex::Female;
    let hers = |his: f32, her: f32| if female { her } else { his };
    let nose = hers(1.0, 0.92);
    b.over(Region::None);
    // skull, flatter on top and at the temples than an egg
    b.skin(Form::ellipsoid(v(0.0, 1.668, -0.011), v(0.067, 0.089, 0.094)), 0.0);
    b.skin(Form::ellipsoid(v(0.0, 1.65, -0.048), v(0.058, 0.059, 0.055)), 0.02);
    for s in SIDES {
        b.skin(Form::ellipsoid(v(s * 0.026, 1.685, -0.03), v(0.046, 0.058, 0.06)), 0.025);
        b.skin(Form::ellipsoid(v(s * 0.023, 1.691, 0.026), v(0.036, 0.04, 0.0475)), 0.025);
    }
    // the middle of the face down to the jaw
    b.skin(Form::ellipsoid(v(0.0, 1.6, 0.016), v(0.05, 0.06, 0.062)), 0.03);
    b.skin(Form::ellipsoid(v(0.0, 1.5775, 0.0555), v(0.033, 0.033, 0.0335)), 0.022);
    b.skin(Form::ellipsoid(v(0.0, 1.5425, 0.066), v(0.0205, 0.0145, 0.0195)), 0.018);
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // brow
        b.skin(Form::capsule(m(0.01, 1.6605, hers(0.0785, 0.0765)), m(0.037, 1.6655, hers(0.066, 0.0645)), hers(0.0085, 0.0068)), 0.018);
        b.skin(Form::capsule(m(0.037, 1.6655, hers(0.066, 0.0645)), m(0.0495, 1.652, 0.0495), hers(0.0075, 0.0062)), 0.016);
        // what's round the eye, and the lids
        b.skin(Form::ellipsoid(m(0.032, 1.6385, 0.0555), v(0.0205, 0.0175, 0.0195)), 0.014);
        b.skin(Form::ellipsoid(m(0.0322, 1.6402, 0.0692), v(0.0146, 0.0124, 0.0134)), 0.009);
        // beside the nose
        b.skin(Form::Ellipsoid { center: m(0.0195, 1.612, 0.0665), radii: v(0.0135, 0.0215, 0.0155), rotation: Quat::from_rotation_z(s * 0.25) }, 0.016);
        // cheekbone and the arch back from it to the ear
        b.skin(Form::Ellipsoid { center: m(0.0435, 1.6155, 0.0465), radii: v(0.019, 0.0145, 0.0185), rotation: Quat::from_rotation_y(s * 0.6) }, 0.018);
        b.skin(Form::capsule(m(0.052, 1.62, 0.034), m(0.058, 1.626, -0.002), 0.0065), 0.022);
        // jaw: up from the corner to the ear, and forward to the chin
        let corner = m(hers(0.0405, 0.0375), hers(1.573, 1.576), 0.0);
        b.over(Region::Face);
        b.skin(Form::capsule(corner - Vec3::Z * 0.002, m(0.0515, 1.618, 0.001), 0.01), 0.022);
        b.skin(Form::capsule(corner, m(0.021, 1.5455, 0.052), 0.011), 0.02);
        b.skin(Form::capsule(m(0.021, 1.5455, 0.052), m(0.008, 1.5405, hers(0.0655, 0.0635)), hers(0.0125, 0.0118)), 0.014);
        // the chewing muscle and the fat of the cheek in front of it
        b.skin(Form::ellipsoid(m(0.0425, 1.592, 0.016), v(0.0125, 0.029, 0.026)), 0.02);
        b.skin(Form::ellipsoid(m(0.033, 1.591, 0.0455), v(0.02, 0.029, 0.024)), 0.018);
        b.over(Region::None);
        // lips, then the nostrils' wings
        b.skin(Form::Cone { a: m(0.004, 1.5758, 0.0888), b: m(0.0225, 1.5705, 0.0785), ra: hers(0.0044, 0.0049), rb: 0.0024 }, 0.008);
        b.skin(Form::ellipsoid(m(0.011, 1.604, 0.0955), v(0.0062, 0.0068, 0.0096) * nose), 0.006);
    }
    b.skin(Form::ellipsoid(v(0.0, 1.5645, 0.0855), v(0.0165, 0.0056, 0.0066)), 0.007);
    // nose
    b.skin(Form::Cone { a: v(0.0, 1.651, 0.0785), b: v(0.0, 1.612, hers(0.101, 0.099)), ra: 0.0058 * nose, rb: 0.0078 * nose }, 0.017);
    b.skin(Form::ellipsoid(v(0.0, 1.61, 0.0905), v(0.0105, 0.0115, 0.0125) * nose), 0.008);
    b.skin(Form::ellipsoid(v(0.0, 1.6065, hers(0.105, 0.103)), v(0.0083, 0.0082, 0.0096) * nose), 0.007);
    b.skin(Form::Cone { a: v(0.0, 1.6, 0.1035), b: v(0.0, 1.597, 0.092), ra: 0.0034 * nose, rb: 0.0045 * nose }, 0.005);
}

/// The skin: a blend of rounded shapes over the skeleton, one for each muscle that shows.
fn outline(b: &mut Builder) {
    let female = b.build.sex == Sex::Female;
    // where a woman's differ, from ANSUR II's breadths over stature (RESEARCH.md, Builds) unless said
    let hers = |his: f32, her: f32| if female { her } else { his };
    head_outline(b);
    // the neck's core: the airway and the spine lie close under its skin whoever it is, so only the muscles either
    // side of it change
    b.over(Region::Neck);
    b.skin(Form::capsule(v(0.0, 1.46, -0.014), v(0.0, 1.575, -0.02), hers(0.049, 0.0475)), 0.025);
    // the larynx stands out of a man's neck; a woman's is smaller and hardly shows
    b.over(Region::None);
    b.skin(Form::sphere(v(0.0, hers(1.508, 1.513), hers(0.034, 0.031)), hers(0.0125, 0.0105)), 0.018);

    // trunk: the ribcage, the waist and the hips flowing into each other, 32 cm across the chest, 30 at the waist and
    // 34 at the hips, then the muscle over them. Her pelvis is broader at the crests of its wings, 0.168 of her height
    // across them against his 0.157, but she's widest lower down, over the tops of her thigh bones. Her waist is drawn
    // in to the figure the user gave, measured off it as shares of her height from crown to sole: 0.13 across the
    // waist at 0.66 of her height, 0.146 across the lowest ribs and 0.21 across the hips at 0.52 to 0.54, the hips
    // rising straight from the waist over the crests of the pelvis, where ANSUR II's average woman's waist is 0.84 of
    // her hips round. What's inside her waist is drawn in with it (see `squeeze`).
    // Someone who trains carries their belly flatter, its wall firmer and less fat inside it, so the muscle over it
    // shows (an estimate: the belly 15% less deep in front and the trunk's forms meeting over half the distance, which
    // is what puts a blended outline out past the forms under it).
    let trained = b.build.muscle >= 2;
    // and so does a woman drawn as the slim figure she is until chosen otherwise
    let firm = |blend: f32| if trained || female { blend * 0.5 } else { blend };
    b.over(Region::Chest);
    b.skin(Form::ellipsoid(v(0.0, 1.345, -0.008), v(hers(0.156, 0.146), 0.135, 0.108)), 0.05);
    // her waist's forms meet over a shorter distance too, as a blend puts the outline out past the forms under it
    b.skin(Form::ellipsoid(v(0.0, 1.215, 0.0), v(hers(0.15, 0.122), 0.15, hers(0.106, 0.102))), hers(0.09, 0.06));
    b.over(Region::Waist);
    b.skin(Form::ellipsoid(v(0.0, 1.09, 0.004), v(hers(0.143, 0.096), 0.13, hers(0.1, 0.092))), firm(0.09));
    b.over(Region::Hips);
    b.skin(Form::ellipsoid(v(0.0, 0.985, -0.004), v(hers(0.16, 0.158), 0.105, hers(0.102, 0.104))), 0.09);
    b.over(Region::Belly);
    let belly = hers(0.066, 0.058) * if trained { 0.85 } else { 1.0 };
    b.skin(Form::ellipsoid(v(0.0, 1.11, 0.04), v(0.1, 0.12, belly)), firm(0.06));
    b.skin(Form::ellipsoid(v(0.0, 0.925, 0.028), v(hers(0.085, 0.078), 0.06, hers(0.066, 0.05))), 0.05);
    b.over(Region::Buttock);
    b.skin(Form::ellipsoid(v(0.0, 0.925, -0.058), v(0.04, 0.07, 0.04)), 0.03);
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // the muscle down each side of the neck to the collarbone, then the slope from the neck to the shoulder, lower
        // on her: her trapezius is slighter, so more of her neck shows above it
        b.muscle(Region::Neck);
        b.skin(Form::Cone { a: m(0.047, 1.588, -0.018), b: m(0.016, 1.468, 0.034), ra: 0.01, rb: 0.0088 }, 0.02);
        b.muscle(Region::Back);
        b.skin(Form::Cone { a: m(0.03, hers(1.5, 1.49), -0.03), b: m(hers(0.16, 0.152), hers(1.437, 1.427), -0.02), ra: hers(0.042, 0.036), rb: hers(0.038, 0.032) }, 0.045);
        // shoulder blades, the broad muscle down from them to the waist, nearer the middle on her narrower ribs, and the
        // two columns either side of the spine
        b.over(Region::Back);
        b.skin(Form::ellipsoid(m(0.09, 1.375, -0.06), v(0.075, 0.085, 0.046)), 0.04);
        b.muscle(Region::Back);
        b.skin(Form::Ellipsoid { center: m(hers(0.112, 0.085), 1.275, -0.038), radii: v(0.046, 0.115, 0.054), rotation: Quat::from_rotation_z(s * -0.14) }, 0.05);
        b.skin(Form::ellipsoid(m(hers(0.078, 0.05), 1.13, -0.04), v(hers(0.066, 0.058), 0.115, 0.06)), hers(0.05, 0.035));
        b.skin(Form::capsule(m(0.033, 1.42, -0.084), m(0.035, 1.05, -0.084), 0.034), 0.035);
        // collarbone and the chest under it
        b.over(Region::None);
        b.skin(Form::Cone { a: m(0.018, 1.447, 0.056), b: m(hers(0.16, 0.152), 1.452, 0.012), ra: 0.0125, rb: 0.016 }, 0.024);
        b.muscle(Region::Chest);
        b.skin(Form::capsule(m(0.03, 1.425, 0.052), m(0.15, 1.43, 0.012), 0.032), 0.045);
        // trained, the chest muscle stands further out and ends in a clear edge over the ribs
        let (pec, edge) = if trained { (m(0.076, 1.347, 0.067), 0.013) } else { (m(0.076, 1.352, 0.062), 0.026) };
        b.skin(Form::Ellipsoid { center: pec, radii: v(0.072, 0.05, 0.035), rotation: Quat::from_rotation_z(s * 0.22) }, edge);
        // the long muscles either side of the navel, and what wraps round from the flank
        b.muscle(Region::Belly);
        if b.build.muscle >= 2 {
            // Trained, each shows as the blocks bands of tendon across it make: three above the navel and a long one
            // below, standing a few millimeters out of the belly with a groove between each.
            for (y, half, z) in [(1.228, 0.024, 0.076), (1.18, 0.022, 0.076), (1.135, 0.021, 0.077), (1.05, 0.057, 0.07)] {
                let x = 0.03 + 0.006 * ((y - 0.985) / 0.265);
                b.skin(Form::ellipsoid(m(x, y, z), v(0.03, half, 0.03)), 0.008);
            }
        } else {
            b.skin(Form::Cone { a: m(0.036, 1.25, 0.072), b: m(0.03, 0.985, 0.066), ra: 0.032, rb: 0.028 }, 0.024);
        }
        b.muscle(Region::Waist);
        b.skin(Form::ellipsoid(m(hers(0.108, 0.066), 1.105, 0.018), v(hers(0.042, 0.034), 0.1, 0.066)), hers(0.04, 0.03));
        // buttocks, and the hip over the top of the thigh: hers sit lower and further back, and her hips are the
        // widest of her, 0.217 of her height against his 0.197
        b.muscle(Region::Buttock);
        b.skin(Form::ellipsoid(m(0.074, hers(0.94, 0.932), hers(-0.052, -0.06)), v(0.078, 0.082, 0.072)), 0.035);
        b.muscle(Region::Hips);
        b.skin(Form::ellipsoid(m(hers(0.125, 0.116), hers(0.935, 0.915), 0.0), v(hers(0.05, 0.054), 0.075, 0.07)), 0.05);
        // the cap of the shoulder; hers slighter and nearer the joint, as the figure the user gave has it 0.111 of her
        // height out at 0.8 of it, which is a slim woman: ANSUR II's women's bideltoid breadth over stature is 0.277
        // and its fifth percentile 0.249, where hers is now 0.24
        b.muscle(Region::Shoulder);
        b.skin(Form::ellipsoid(m(hers(0.187, 0.164), 1.402, 0.0), v(hers(0.05, 0.046), 0.062, 0.053)), 0.035);
    }
    if female {
        // fat over the outside of her hip from the crest of the pelvis down over the top of the thigh bone, where she's
        // widest (Annunziata et al.: 10.8 mm at the hip and 15.5 on the thigh against a man's 6.3), and the mons over
        // her pubic bone
        b.over(Region::Hips);
        for s in SIDES {
            b.skin(Form::ellipsoid(v(s * 0.105, 0.965, -0.01), v(0.07, 0.13, 0.075)), 0.04);
        }
        b.over(Region::Mons);
        b.skin(Form::ellipsoid(v(0.0, 0.9, 0.064), v(0.046, 0.028, 0.019)), 0.02);
        b.pin = Some(2);
        for s in SIDES {
            let (center, radii, turn) = breast(&b.build, s);
            let tip = center + turn * Vec3::Z * radii.z;
            b.over(Region::Breast);
            b.skin(Form::Ellipsoid { center, radii, rotation: turn }, 0.035);
            // the lower part, fuller and rounder, which the nipple is a little above
            b.skin(Form::Ellipsoid { center: center + turn * v(0.0, -0.016, -0.003) * radii.y / 0.05, radii: v(0.054, 0.042, 0.041) * radii.y / 0.05, rotation: turn }, 0.03);
            // the areola, a little raised, 4 cm across, and the nipple
            b.over(Region::None);
            b.skin(Form::Ellipsoid { center: tip - turn * Vec3::Z * 0.0015, radii: v(0.019, 0.019, 0.0035), rotation: turn }, 0.006);
            b.skin(Form::capsule(tip, tip + turn * Vec3::Z * 0.0055, 0.0052), 0.003);
        }
        b.pin = None;
    }

    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // thigh: round the bone, then the quadriceps with the bulge inside the knee, and the hamstrings
        b.muscle(Region::Thigh);
        // hers full at the top and tapering to a slim knee
        b.skin(Form::Cone { a: m(0.092, 0.86, 0.0), b: m(0.09, 0.54, 0.0), ra: hers(0.079, 0.076), rb: hers(0.052, 0.048) }, 0.05);
        if female {
            // fat inside the top of her thigh, so her thighs meet there; low enough on the thigh to be drawn with it
            // when the legs are spread for the skin (see `flesh::spread`)
            b.over(Region::Thigh);
            b.skin(Form::ellipsoid(m(0.047, 0.715, 0.004), v(0.038, 0.12, 0.05)), 0.03);
            b.muscle(Region::Thigh);
        }
        b.skin(Form::ellipsoid(m(0.098, 0.71, 0.026), v(hers(0.058, 0.05), 0.15, 0.052)), 0.03);
        b.skin(Form::ellipsoid(m(0.068, 0.575, 0.02), v(0.028, 0.045, 0.032)), 0.025);
        b.skin(Form::ellipsoid(m(0.09, 0.71, -0.03), v(0.055, 0.14, 0.048)), 0.03);
        // knee, with the kneecap standing out of it
        b.over(Region::Knee);
        b.skin(Form::sphere(m(0.09, 0.505, 0.002), hers(0.05, 0.046)), 0.035);
        b.skin(Form::ellipsoid(m(0.09, 0.508, 0.038), v(0.025, 0.029, 0.02) * hers(1.0, 0.92)), 0.022);
        // shin and the two heads of the calf, the inner one lower, down to the tendon and the ankle bones; hers sit
        // higher and further apart, so her calf is fullest just under the knee as in the figure the user gave
        // the front of the shin is the tibia under the skin, so its form doesn't swell or shrink with muscle as the
        // calf's two heads do
        b.over(Region::Calf);
        b.skin(Form::Cone { a: m(0.09, 0.465, 0.0), b: m(0.09, 0.1, -0.004), ra: 0.046, rb: 0.028 }, 0.035);
        b.muscle(Region::Calf);
        b.skin(Form::ellipsoid(m(hers(0.076, 0.071), hers(0.355, 0.375), -0.027), v(0.032, 0.092, 0.037)), 0.028);
        b.skin(Form::ellipsoid(m(hers(0.104, 0.109), hers(0.37, 0.39), -0.026), v(0.031, 0.085, 0.035)), 0.028);
        b.over(Region::None);
        b.skin(Form::capsule(m(0.09, 0.26, -0.032), m(0.09, 0.04, -0.05), hers(0.0205, 0.0185)), 0.03);
        b.skin(Form::sphere(m(0.09, 0.07, -0.008), hers(0.032, 0.029)), 0.02);
        b.skin(Form::ellipsoid(m(0.066, 0.08, -0.002), v(0.012, 0.014, 0.013)), 0.012);
        b.skin(Form::ellipsoid(m(0.117, 0.07, -0.01), v(0.011, 0.014, 0.012)), 0.012);
        // arm, hanging with the palm against the thigh: biceps in front, triceps behind, the elbow's point
        b.muscle(Region::UpperArm);
        // hers starts inside the shoulder joint, not outside it, and her biceps and triceps lie over the bone rather than
        // out past it: her shoulders are narrower and her arms slimmer
        b.skin(Form::Cone { a: m(hers(0.19, 0.172), 1.4, 0.0), b: m(0.2, 1.17, 0.0), ra: 0.046, rb: 0.036 }, 0.02);
        b.skin(Form::ellipsoid(m(hers(0.199, 0.193), 1.285, 0.02), v(0.034, 0.07, 0.034)), 0.02);
        b.skin(Form::ellipsoid(m(hers(0.202, 0.196), 1.3, -0.022), v(0.034, 0.078, 0.033)), 0.02);
        b.over(Region::None);
        b.skin(Form::sphere(m(0.2, 1.15, -0.008), hers(0.034, 0.03)), 0.02);
        b.skin(Form::sphere(m(0.2, 1.148, -0.032), hers(0.012, 0.01)), 0.014);
        // forearm, thickest just under the elbow
        b.muscle(Region::Forearm);
        b.skin(Form::Cone { a: m(0.2, 1.13, 0.0), b: m(0.2, 0.89, 0.0), ra: 0.039, rb: 0.025 }, 0.02);
        b.skin(Form::ellipsoid(m(0.208, 1.075, 0.01), v(0.033, 0.07, 0.034)), 0.025);
        b.skin(Form::ellipsoid(m(0.194, 1.065, -0.008), v(0.033, 0.075, 0.033)), 0.025);
        b.muscle(Region::Hand);
        b.skin(Form::ellipsoid(m(0.2, 0.875, 0.004), v(0.02, 0.025, 0.033)), 0.015);
        b.skin(Form::ellipsoid(m(0.2, 0.828, 0.003), v(0.0145, 0.052, 0.041)), 0.015);
        // the heel of the thumb, then the fingers off the end of the palm
        b.skin(Form::ellipsoid(m(0.192, 0.84, 0.025), v(0.014, 0.028, 0.015)), 0.01);
        for f in &FINGERS {
            let (knuckle, tip) = (f.knuckle, f.tip());
            b.skin(Form::Cone { a: m(knuckle.x, knuckle.y, knuckle.z), b: m(tip.x, tip.y, tip.z), ra: f.thick.0, rb: f.thick.1 }, 0.003);
        }
        let [base, middle, tip] = THUMB.map(|p| m(p.x, p.y, p.z));
        b.skin(Form::Cone { a: base, b: middle, ra: 0.0125, rb: 0.0102 }, 0.008);
        b.skin(Form::Cone { a: middle, b: tip, ra: 0.0102, rb: 0.0078 }, 0.003);
        // foot: the heel, the instep down to the ball and the outer edge, with the arch left between them, then toes
        b.over(Region::None);
        b.skin(Form::ellipsoid(m(0.09, 0.033, -0.036), v(0.031, 0.034, 0.036)), 0.025);
        b.skin(Form::Cone { a: m(0.088, 0.062, 0.012), b: m(0.08, 0.03, 0.115), ra: 0.028, rb: 0.018 }, 0.03);
        b.skin(Form::Cone { a: m(0.104, 0.022, -0.01), b: m(0.112, 0.018, 0.1), ra: 0.021, rb: 0.017 }, 0.03);
        b.skin(Form::Ellipsoid { center: m(0.0925, 0.0215, 0.12), radii: v(0.041, 0.0195, 0.034), rotation: Quat::from_rotation_y(s * 0.3) }, 0.02);
        for (root, tip, (ra, rb)) in TOES {
            b.skin(Form::Cone { a: m(root.x, root.y, root.z), b: m(tip.x, tip.y, tip.z), ra, rb }, 0.0035);
        }
        // arm, hanging with the palm against the thigh
        b.muscle(Region::UpperArm);
        b.skin(Form::Cone { a: m(hers(0.19, 0.172), 1.4, 0.0), b: m(0.2, 1.17, 0.0), ra: 0.046, rb: 0.036 }, 0.015);
        b.skin(Form::ellipsoid(m(hers(0.2, 0.194), 1.3, 0.018), v(0.036, 0.07, 0.033)), 0.02);
        b.over(Region::None);
        b.skin(Form::sphere(m(0.2, 1.15, -0.008), hers(0.034, 0.03)), 0.015);
        b.muscle(Region::Forearm);
        b.skin(Form::Cone { a: m(0.2, 1.13, 0.0), b: m(0.2, 0.89, 0.0), ra: 0.04, rb: 0.025 }, 0.015);
        b.muscle(Region::Hand);
        b.skin(Form::ellipsoid(m(0.2, 0.875, 0.004), v(0.02, 0.025, 0.033)), 0.015);
        b.skin(Form::ellipsoid(m(0.2, 0.828, 0.003), v(0.0145, 0.052, 0.041)), 0.015);
        // the heel of the thumb, then the fingers off the end of the palm
        b.skin(Form::ellipsoid(m(0.192, 0.84, 0.025), v(0.014, 0.028, 0.015)), 0.01);
        for f in &FINGERS {
            let (knuckle, tip) = (f.knuckle, f.tip());
            b.skin(Form::Cone { a: m(knuckle.x, knuckle.y, knuckle.z), b: m(tip.x, tip.y, tip.z), ra: f.thick.0, rb: f.thick.1 }, 0.003);
        }
        let [base, middle, tip] = THUMB.map(|p| m(p.x, p.y, p.z));
        b.skin(Form::Cone { a: base, b: middle, ra: 0.0125, rb: 0.0102 }, 0.008);
        b.skin(Form::Cone { a: middle, b: tip, ra: 0.0102, rb: 0.0078 }, 0.003);
    }
    if b.build.genitals {
        genitals_outside(b);
    }
}

/// The genitals' skin. A man's penis hangs over his scrotum, which holds the testes side by side between the tops of
/// his thighs. A woman's outer lips run back from the mons under her pubic arch to the perineum, closed on each other
/// as she stands; what's between them is inside (see `sexed`).
fn genitals_outside(b: &mut Builder) {
    b.pin = Some(0);
    if b.build.sex == Sex::Male {
        let (root, tip) = SHAFT;
        let along = (tip - root).normalize();
        b.over(Region::Bare);
        b.skin(Form::capsule(root, tip, SHAFT_RADIUS), 0.006);
        // the glans under the foreskin, a little broader at its rim than the shaft
        b.skin(Form::Ellipsoid { center: tip + along * 0.006, radii: v(0.0154, 0.0165, 0.0156), rotation: Quat::from_rotation_arc(Vec3::NEG_Y, along) }, 0.004);
        for (middle, radii) in TESTES {
            b.skin(Form::ellipsoid(middle, radii + Vec3::splat(SCROTUM)), 0.01);
        }
        // the neck of the scrotum under the root of the penis
        b.skin(Form::ellipsoid(v(0.0, 0.86, 0.05), v(0.028, 0.025, 0.024)), 0.012);
    } else {
        // each outer lip is a fold of skin round fat, about 8 cm long (Kreklau et al. 2018) and a centimeter thick
        b.over(Region::Mons);
        for s in SIDES {
            for pair in sided(s, &LABIUM).windows(2) {
                b.skin(Form::capsule(pair[0], pair[1], 0.011), 0.004);
            }
        }
    }
    b.pin = None;
}

/// The head they collide with, as it was when their balance was tuned on it.
fn mannequin_head(b: &mut Builder) {
    b.skin(Form::ellipsoid(v(0.0, 1.663, -0.01), v(0.073, 0.095, 0.094)), 0.0);
    b.skin(Form::ellipsoid(v(0.0, 1.597, 0.018), v(0.055, 0.07, 0.071)), 0.025);
    b.skin(Form::ellipsoid(v(0.0, 1.535, 0.066), v(0.018, 0.015, 0.016)), 0.02);
    b.skin(Form::capsule(v(-0.034, 1.664, 0.077), v(0.034, 1.664, 0.077), 0.009), 0.016);
    b.skin(Form::Cone { a: v(0.0, 1.652, 0.084), b: v(0.0, 1.611, 0.103), ra: 0.007, rb: 0.0086 }, 0.012);
    b.skin(Form::ellipsoid(v(0.0, 1.6065, 0.1005), v(0.0095, 0.0095, 0.0138)), 0.005);
    b.skin(Form::ellipsoid(v(0.0, 1.571, 0.0595), v(0.034, 0.032, 0.0295)), 0.02);
    b.skin(Form::capsule(v(-0.018, 1.5705, 0.0838), v(0.018, 1.5705, 0.0838), 0.0048), 0.007);
    b.skin(Form::ellipsoid(v(0.0, 1.5725, 0.0868), v(0.013, 0.0045, 0.0045)), 0.005);
    b.skin(Form::ellipsoid(v(0.0, 1.562, 0.0862), v(0.016, 0.005, 0.0052)), 0.006);
    for s in SIDES {
        b.skin(Form::ellipsoid(v(s * 0.032, 1.641, 0.06), v(0.021, 0.017, 0.0235)), 0.016);
        b.skin(Form::sphere(v(s * 0.0115, 1.6055, 0.0955), 0.0068), 0.006);
        b.skin(Form::ellipsoid(v(s * 0.046, 1.6185, 0.045), v(0.02, 0.014, 0.024)), 0.022);
        b.skin(Form::ellipsoid(v(s * 0.052, 1.622, 0.012), v(0.021, 0.017, 0.034)), 0.02);
        b.skin(Form::ellipsoid(v(s * 0.074, 1.635, -0.008), v(0.009, 0.03, 0.017)), 0.005);
        b.skin(Form::capsule(v(s * 0.041, 1.573, -0.002), v(s * 0.03, 1.546, 0.045), 0.0162), 0.02);
        b.skin(Form::ellipsoid(v(s * 0.044, 1.588, 0.02), v(0.0195, 0.032, 0.032)), 0.025);
        b.skin(Form::capsule(v(s * 0.03, 1.546, 0.045), v(s * 0.008, 1.534, 0.066), 0.0166), 0.015);
    }
}

/// What the solver takes them for: the same proportions, smooth, without the muscle. Standing and walking were
/// worked out on this, and nothing anyone bumps into can tell the difference.
pub(crate) fn mannequin() -> Anatomy {
    let mut made = Builder::default();
    let b = &mut made;
    mannequin_head(b);
    b.skin(Form::capsule(v(0.0, 1.46, -0.012), v(0.0, 1.565, -0.008), 0.055), 0.03);

    // trunk
    b.skin(Form::ellipsoid(v(0.0, 1.36, -0.005), v(0.16, 0.11, 0.105)), 0.04);
    b.skin(Form::ellipsoid(v(0.0, 1.22, 0.004), v(0.15, 0.125, 0.107)), 0.06);
    b.skin(Form::ellipsoid(v(0.0, 1.03, -0.005), v(0.155, 0.12, 0.1)), 0.06);
    b.skin(Form::ellipsoid(v(0.0, 1.12, 0.035), v(0.11, 0.1, 0.07)), 0.05);
    b.skin(Form::ellipsoid(v(0.0, 0.93, 0.03), v(0.09, 0.06, 0.065)), 0.04);
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // shoulder blades and the flanks fill out the back
        b.skin(Form::ellipsoid(m(0.09, 1.38, -0.06), v(0.075, 0.085, 0.045)), 0.04);
        b.skin(Form::ellipsoid(m(0.075, 1.17, -0.045), v(0.07, 0.12, 0.06)), 0.04);
        b.skin(Form::Cone { a: m(0.03, 1.49, -0.03), b: m(0.16, 1.44, -0.02), ra: 0.04, rb: 0.035 }, 0.04);
        b.skin(Form::capsule(m(0.02, 1.435, 0.055), m(0.16, 1.445, 0.01), 0.03), 0.04);
        b.skin(Form::ellipsoid(m(0.075, 1.345, 0.058), v(0.068, 0.045, 0.034)), 0.045);
        b.skin(Form::capsule(m(0.035, 1.42, -0.085), m(0.035, 1.06, -0.085), 0.035), 0.04);
        b.skin(Form::sphere(m(0.07, 0.93, -0.055), 0.075), 0.05);
        b.skin(Form::sphere(m(0.185, 1.415, 0.0), 0.05), 0.04);
    }

    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // leg
        b.skin(Form::Cone { a: m(0.09, 0.87, 0.0), b: m(0.09, 0.53, 0.0), ra: 0.08, rb: 0.05 }, 0.05);
        b.skin(Form::sphere(m(0.09, 0.5, 0.008), 0.047), 0.03);
        b.skin(Form::Cone { a: m(0.09, 0.47, 0.0), b: m(0.09, 0.1, -0.004), ra: 0.044, rb: 0.028 }, 0.03);
        b.skin(Form::ellipsoid(m(0.09, 0.37, -0.022), v(0.045, 0.09, 0.04)), 0.035);
        b.skin(Form::capsule(m(0.09, 0.26, -0.035), m(0.09, 0.04, -0.05), 0.022), 0.03);
        b.skin(Form::sphere(m(0.09, 0.07, -0.008), 0.032), 0.02);
        b.skin(Form::Cone { a: m(0.09, 0.035, -0.035), b: m(0.09, 0.025, 0.17), ra: 0.035, rb: 0.025 }, 0.03);
        b.skin(Form::ellipsoid(m(0.09, 0.03, 0.11), v(0.042, 0.028, 0.05)), 0.025);
        // arm, hanging with the palm against the thigh
        b.skin(Form::Cone { a: m(0.19, 1.4, 0.0), b: m(0.2, 1.17, 0.0), ra: 0.046, rb: 0.036 }, 0.015);
        b.skin(Form::ellipsoid(m(0.2, 1.3, 0.018), v(0.036, 0.07, 0.033)), 0.02);
        b.skin(Form::sphere(m(0.2, 1.15, -0.008), 0.034), 0.015);
        b.skin(Form::Cone { a: m(0.2, 1.13, 0.0), b: m(0.2, 0.89, 0.0), ra: 0.04, rb: 0.025 }, 0.015);
        b.skin(Form::ellipsoid(m(0.2, 0.875, 0.004), v(0.02, 0.025, 0.033)), 0.015);
        b.skin(Form::ellipsoid(m(0.2, 0.828, 0.003), v(0.0145, 0.052, 0.041)), 0.015);
        // the heel of the thumb, then the fingers off the end of the palm
        b.skin(Form::ellipsoid(m(0.192, 0.84, 0.025), v(0.014, 0.028, 0.015)), 0.01);
        for f in &FINGERS {
            let (knuckle, tip) = (f.knuckle, f.tip());
            b.skin(Form::Cone { a: m(knuckle.x, knuckle.y, knuckle.z), b: m(tip.x, tip.y, tip.z), ra: f.thick.0, rb: f.thick.1 }, 0.003);
        }
        let [base, middle, tip] = THUMB.map(|p| m(p.x, p.y, p.z));
        b.skin(Form::Cone { a: base, b: middle, ra: 0.0125, rb: 0.0102 }, 0.008);
        b.skin(Form::Cone { a: middle, b: tip, ra: 0.0102, rb: 0.0078 }, 0.003);
    }
    made.anatomy
}

fn head(b: &mut Builder) {
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        b.name(Kind::Organ, sided_name(s, "eye"));
        b.part(Form::ellipsoid(m(0.032, 1.64, 0.08), v(0.0045, 0.0045, 0.002)), Tissue::Lens);
        b.part(Form::sphere(m(0.032, 1.64, 0.069), 0.012), Tissue::Eye);
        // the nerve behind it, the four straight muscles that turn it, and the gland its tears come from
        b.name(Kind::Nerve, sided_name(s, "optic nerve"));
        b.part(Form::capsule(m(0.03, 1.64, 0.056), m(0.012, 1.643, 0.02), 0.002), Tissue::Nerve);
        b.name(Kind::Muscle, sided_name(s, "eye muscles"));
        for (x, y) in [(0.0118, 0.0), (-0.0118, 0.0), (0.0, 0.0118), (0.0, -0.0118)] {
            b.part(Form::Cone { a: m(0.032 + x, 1.64 + y, 0.0675), b: m(0.02, 1.641, 0.036), ra: 0.0015, rb: 0.0022 }, Tissue::Muscle);
        }
        b.name(Kind::Organ, sided_name(s, "tear gland"));
        b.part(Form::ellipsoid(m(0.0415, 1.6495, 0.0605), v(0.0055, 0.0035, 0.006)), Tissue::Pancreas);
        b.name(Kind::Organ, sided_name(s, "eye"));
        b.part(Form::sphere(m(0.032, 1.64, 0.063), 0.017), Tissue::Fat);
    }
    // the arteries and veins of the face and scalp, and those that tear when the skull's cracked
    for s in SIDES {
        b.vessel(sided_name(s, "facial artery"), &sided(s, &[(0.026, 1.55, 0.004), (0.0345, 1.5525, 0.028), (0.0275, 1.575, 0.0655), (0.018, 1.603, 0.0745), (0.0155, 1.633, 0.0685)]), 0.0013, true);
        b.vessel(sided_name(s, "temporal artery"), &sided(s, &[(0.026, 1.585, 0.0), (0.055, 1.603, -0.006), (0.063, 1.64, 0.0), (0.0625, 1.682, 0.018)]), 0.0012, true);
        b.vessel(sided_name(s, "meningeal artery"), &sided(s, &[(0.05, 1.62, 0.015), (0.0605, 1.65, 0.008), (0.0585, 1.69, -0.004)]), 0.0011, true);
        b.name(Kind::Nerve, sided_name(s, "facial nerve"));
        for branch in [[(0.0525, 1.608, -0.008), (0.056, 1.625, 0.03), (0.05, 1.652, 0.05)], [(0.0525, 1.608, -0.008), (0.0535, 1.596, 0.025), (0.036, 1.585, 0.058)], [(0.0525, 1.608, -0.008), (0.0475, 1.57, 0.012), (0.0265, 1.552, 0.05)]] {
            b.tube(&sided(s, &branch), 0.0009, Tissue::Nerve);
        }
        // the glands spit comes from, and the tonsils
        b.name(Kind::Organ, sided_name(s, "parotid gland"));
        b.part(Form::ellipsoid(v(s * 0.0535, 1.597, -0.008), v(0.0075, 0.021, 0.0125)), Tissue::Pancreas);
        b.name(Kind::Organ, sided_name(s, "submandibular gland"));
        b.part(Form::ellipsoid(v(s * 0.0265, 1.5485, 0.018), v(0.0075, 0.007, 0.0125)), Tissue::Pancreas);
        b.name(Kind::Organ, sided_name(s, "tonsil"));
        b.part(Form::ellipsoid(v(s * 0.0125, 1.573, 0.019), v(0.0045, 0.0095, 0.0055)), Tissue::Tongue);
    }
    b.vessel("sagittal sinus", &[v(0.0, 1.712, 0.052), v(0.0, 1.7345, 0.0), v(0.0, 1.716, -0.06), v(0.0, 1.675, -0.089)], 0.003, false);
    b.name(Kind::Organ, "pituitary gland");
    b.part(Form::sphere(v(0.0, 1.637, 0.012), 0.0045), Tissue::Thyroid);

    // brain: lateral ventricles, brainstem, the cerebellum under the back of the cerebrum, the
    // cerebrum down to eye level with its temporal lobes, then the fluid round them
    b.name(Kind::Organ, "cerebrum");
    b.role(Role::Brain);
    for s in SIDES {
        b.part(Form::ellipsoid(v(s * 0.011, 1.685, -0.005), v(0.005, 0.009, 0.032)), Tissue::Fluid);
    }
    b.name(Kind::Organ, "brainstem");
    b.role(Role::Brainstem);
    b.part(Form::Cone { a: v(0.0, 1.655, -0.018), b: v(0.0, 1.585, -0.024), ra: 0.012, rb: 0.0085 }, Tissue::Nerve);
    b.name(Kind::Organ, "cerebellum");
    b.role(Role::Brain);
    b.part(Form::ellipsoid(v(0.0, 1.62, -0.048), v(0.042, 0.022, 0.028)), Tissue::Brain);
    b.name(Kind::Organ, "cerebrum");
    b.part(Form::ellipsoid(v(0.0, 1.668, -0.01), v(0.06, 0.063, 0.078)), Tissue::Brain);
    for s in SIDES {
        b.part(Form::ellipsoid(v(s * 0.04, 1.625, 0.005), v(0.016, 0.02, 0.035)), Tissue::Brain);
    }
    b.name(Kind::Other, "meninges");
    b.part(Form::ellipsoid(v(0.0, 1.668, -0.009), v(0.0615, 0.066, 0.081)), Tissue::Fluid);

    // nose, sinuses, throat and mouth
    b.name(Kind::Airway, "nose");
    b.part(Form::ellipsoid(v(0.0, 1.618, 0.075), v(0.0015, 0.0175, 0.0235)), Tissue::Cartilage);
    for s in SIDES {
        b.part(Form::ellipsoid(v(s * 0.0075, 1.61, 0.058), v(0.0025, 0.0045, 0.02)), Tissue::Tongue);
        b.part(Form::ellipsoid(v(s * 0.0075, 1.622, 0.056), v(0.0022, 0.0035, 0.017)), Tissue::Tongue);
    }
    b.part(Form::ellipsoid(v(0.0, 1.615, 0.06), v(0.011, 0.024, 0.03)), Tissue::Air);
    b.name(Kind::Airway, "sinuses");
    for s in SIDES {
        b.part(Form::ellipsoid(v(s * 0.027, 1.607, 0.055), v(0.012, 0.015, 0.016)), Tissue::Air);
    }
    b.part(Form::ellipsoid(v(0.0, 1.672, 0.077), v(0.013, 0.008, 0.006)), Tissue::Air);
    b.name(Kind::Airway, "throat");
    b.part(Form::capsule(v(0.0, 1.605, 0.02), v(0.0, 1.52, 0.015), 0.008), Tissue::Air);
    b.name(Kind::Airway, "mouth");
    b.part(Form::ellipsoid(v(0.0, 1.567, 0.06), v(0.018, 0.003, 0.025)), Tissue::Air);
    b.name(Kind::Organ, "tongue");
    b.part(Form::ellipsoid(v(0.0, 1.553, 0.045), v(0.022, 0.013, 0.035)), Tissue::Tongue);
    let arch = [(0.026, 0.045), (0.022, 0.065), (0.012, 0.079), (0.0, 0.083), (-0.012, 0.079), (-0.022, 0.065), (-0.026, 0.045)];
    // the lower ones shut behind the upper
    for (y, behind, name) in [(1.576, 0.0, "upper teeth"), (1.559, 0.0035, "lower teeth")] {
        b.name(Kind::Bone, name);
        let teeth: Vec<Vec3> = arch.iter().map(|&(x, z)| v(x * (1.0 - 20.0 * behind), y, z - behind)).collect();
        b.tube(&teeth, 0.0045, Tissue::Tooth);
    }

    // jaw, upper jaw, cheekbones, then the skull round everything. A woman's jaw is narrower at its corners and her
    // chin smaller (estimates, as for her face's skin).
    let female = b.build.sex == Sex::Female;
    let hers = |his: f32, her: f32| if female { her } else { his };
    let corner = (hers(0.0425, 0.039), hers(1.566, 1.569), -0.002);
    let half = [corner, (hers(0.0325, 0.0305), 1.553, 0.029), (0.0215, 1.5455, 0.0515)];
    let chin = v(0.0, 1.5415, hers(0.071, 0.069));
    let jaw: Vec<Vec3> = half.iter().map(|&(x, y, z)| v(x, y, z)).chain([chin]).chain(half.iter().rev().map(|&(x, y, z)| v(-x, y, z))).collect();
    b.name(Kind::Bone, "jaw");
    b.tube(&jaw, 0.0072, Tissue::SpongyBone);
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        b.name(Kind::Bone, "jaw");
        b.part(Form::capsule(m(corner.0, corner.1, corner.2), m(0.05, 1.612, -0.004), 0.0062), Tissue::SpongyBone);
        b.name(Kind::Bone, sided_name(s, "cheekbone"));
        b.part(Form::capsule(m(0.042, 1.615, 0.055), m(0.061, 1.625, 0.004), 0.0055), Tissue::SpongyBone);
    }
    b.name(Kind::Bone, "upper jaw");
    b.part(Form::ellipsoid(v(0.0, 1.588, 0.06), v(0.032, 0.012, 0.026)), Tissue::SpongyBone);
    b.name(Kind::Bone, "skull");
    b.role(Role::Skull);
    b.part(Form::ellipsoid(v(0.0, 1.655, -0.006), v(0.069, 0.088, 0.091)), Tissue::SpongyBone);
}

fn neck(b: &mut Builder) {
    // voice box, thyroid, windpipe down to where it forks behind the heart
    b.name(Kind::Airway, "larynx");
    b.role(Role::Windpipe);
    b.part(Form::capsule(v(0.0, 1.54, 0.03), v(0.0, 1.51, 0.03), 0.006), Tissue::Air);
    // a woman's larynx is smaller, its cartilage meeting at a wider angle in front (estimate)
    let larynx = if b.build.sex == Sex::Female { 0.85 } else { 1.0 };
    b.part(Form::Cone { a: v(0.0, 1.5245, 0.028), b: v(0.0, 1.505, 0.0285), ra: 0.0135 * larynx, rb: 0.0125 * larynx }, Tissue::Cartilage);
    b.name(Kind::Airway, "epiglottis");
    b.part(Form::Ellipsoid { center: v(0.0, 1.551, 0.024), radii: v(0.008, 0.011, 0.0014), rotation: Quat::from_rotation_x(0.3) }, Tissue::Cartilage);
    b.name(Kind::Organ, "thyroid");
    for s in SIDES {
        b.part(Form::ellipsoid(v(s * 0.018, 1.495, 0.028), v(0.009, 0.02, 0.008)), Tissue::Thyroid);
    }
    let trachea = [v(0.0, 1.51, 0.03), v(0.0, 1.46, 0.025), v(0.0, 1.38, 0.005)];
    b.name(Kind::Airway, "trachea");
    b.role(Role::Windpipe);
    b.tube(&trachea, 0.007, Tissue::Air);
    b.tube(&trachea, 0.009, Tissue::Airway);

    // carotid arteries up beside the windpipe, the jugular veins outside them
    for s in SIDES {
        b.vessel(sided_name(s, "carotid artery"), &sided(s, &[(0.022, 1.445, 0.022), (0.026, 1.53, 0.012), (0.026, 1.585, 0.0)]), 0.0035, true);
        b.vessel(sided_name(s, "jugular vein"), &sided(s, &[(0.022, 1.43, 0.025), (0.028, 1.45, 0.02), (0.033, 1.53, 0.01), (0.035, 1.59, -0.005)]), 0.006, false);
    }

    // up through the neck bones to the back of the brain, then the nerves down beside the carotids and out to the arms
    for s in SIDES {
        b.vessel(sided_name(s, "vertebral artery"), &sided(s, &[(0.024, 1.445, 0.0), (0.023, 1.485, -0.018), (0.024, 1.565, -0.02), (0.008, 1.6, -0.016)]), 0.0018, true);
        b.name(Kind::Nerve, sided_name(s, "vagus nerve"));
        b.tube(&sided(s, &[(0.0295, 1.585, -0.002), (0.0285, 1.53, 0.0065), (0.0255, 1.445, 0.015), (0.02, 1.39, -0.004), (0.012, 1.3, -0.006)]), 0.0013, Tissue::Nerve);
        b.name(Kind::Nerve, sided_name(s, "brachial plexus"));
        b.tube(&sided(s, &[(0.024, 1.51, -0.018), (0.065, 1.462, -0.002), (0.14, 1.412, -0.004)]), 0.003, Tissue::Nerve);
    }

    // gullet, behind the windpipe and in front of the spine, through the diaphragm to the stomach
    let gullet = [v(0.0, 1.52, 0.01), v(0.0, 1.46, 0.004), v(-0.002, 1.38, -0.012), v(-0.004, 1.3, -0.014), v(0.008, 1.25, 0.002), v(0.032, 1.235, 0.012)];
    b.name(Kind::Organ, "esophagus");
    b.tube(&gullet, 0.009, Tissue::Esophagus);
}

/// How far forward the vertebral bodies are at height `y`: forward in the neck, back through the
/// chest, forward again in the small of the back.
pub(crate) fn spine_z(y: f32) -> f32 {
    const CURVE: [(f32, f32); 7] = [(1.585, -0.01), (1.49, -0.018), (1.468, -0.022), (1.354, -0.042), (1.218, -0.036), (1.12, -0.022), (1.05, -0.026)];
    match CURVE.iter().position(|&(top, _)| top < y) {
        Some(0) => CURVE[0].1,
        None => CURVE[CURVE.len() - 1].1,
        Some(i) => {
            let ((y0, z0), (y1, z1)) = (CURVE[i - 1], CURVE[i]);
            mix(z0, z1, (y0 - y) / (y0 - y1))
        }
    }
}

struct Vertebra {
    y: f32,
    half_height: f32,
    /// Half-width and half-depth of the body.
    width: f32,
    depth: f32,
    /// Radius of the spinal canal.
    canal: f32,
    /// Spinous process: how far back it reaches and how far down it slopes.
    spinous: (f32, f32),
    /// How far out the transverse processes reach.
    transverse: f32,
}

impl Vertebra {
    fn body(&self) -> Vec3 {
        v(0.0, self.y, spine_z(self.y))
    }

    fn canal_center(&self) -> Vec3 {
        self.body() - Vec3::Z * (self.depth + self.canal)
    }
}

/// C2 to C7, T1 to T12, L1 to L5.
fn vertebrae() -> Vec<Vertebra> {
    let mut list = Vec::with_capacity(23);
    for k in 0..6 {
        let t = k as f32 / 5.0;
        list.push(Vertebra { y: 1.572 - 0.0164 * k as f32, half_height: 0.0055, width: mix(0.009, 0.012, t), depth: 0.008, canal: 0.0075, spinous: (0.02, 0.005), transverse: 0.025 });
    }
    for k in 0..12 {
        let t = k as f32 / 11.0;
        list.push(Vertebra {
            y: 1.468 - 0.0227 * k as f32,
            half_height: mix(0.008, 0.0095, t),
            width: mix(0.013, 0.019, t),
            depth: mix(0.011, 0.015, t),
            canal: 0.0065,
            spinous: (0.028, 0.018),
            transverse: 0.032,
        });
    }
    for k in 0..5 {
        let t = k as f32 / 4.0;
        list.push(Vertebra {
            y: 1.19 - 0.035 * k as f32,
            half_height: mix(0.012, 0.013, t),
            width: mix(0.021, 0.025, t),
            depth: mix(0.016, 0.018, t),
            canal: 0.0075,
            spinous: (0.03, 0.004),
            transverse: 0.042,
        });
    }
    list
}

/// C2 to L5 by their place in `vertebrae`.
fn vertebra_name(k: usize) -> String {
    match k {
        0..=5 => format!("C{}", k + 2),
        6..=17 => format!("T{}", k - 5),
        _ => format!("L{}", k - 17),
    }
}

fn spine(b: &mut Builder) {
    let bones = vertebrae();
    // the cord ends at L1 and the nerve roots carry on down into the sacrum; each stretch is named
    // by the vertebra it starts at, the first by the atlas (C1) the skull sits on
    let mut cord = vec![v(0.0, 1.585, -0.024)];
    cord.extend(bones.iter().map(Vertebra::canal_center));
    cord.push(v(0.0, 1.0, -0.06));
    let stretch = |b: &mut Builder, k: usize| {
        if k < 20 {
            b.name(Kind::Nerve, format!("spinal cord at {}", if k == 0 { "C1".to_string() } else { vertebra_name(k - 1) }));
        } else {
            b.name(Kind::Nerve, "cauda equina");
        }
        b.role(Role::Cord(k as u8 + 1));
    };
    for (tissue, radius) in [(Tissue::Nerve, 0.0045), (Tissue::Fluid, 0.0068)] {
        for (k, pair) in cord.windows(2).enumerate() {
            stretch(b, k);
            b.part(Form::capsule(pair[0], pair[1], radius), tissue);
        }
    }

    for (k, bone) in bones.iter().enumerate() {
        b.name(Kind::Bone, format!("{} vertebra", vertebra_name(k)));
        let canal = bone.canal_center();
        b.part(Form::ellipsoid(bone.body(), v(bone.width, bone.half_height, bone.depth)), Tissue::SpongyBone);
        b.part(Form::ellipsoid(canal, v(bone.canal + 0.005, bone.half_height, bone.canal + 0.004)), Tissue::SpongyBone);
        let back = canal - Vec3::Z * (bone.canal + 0.003);
        let (reach, slope) = bone.spinous;
        b.part(Form::Cone { a: back, b: back - v(0.0, slope, reach), ra: 0.005, rb: 0.004 }, Tissue::SpongyBone);
        for s in SIDES {
            b.part(Form::capsule(canal + v(s * 0.008, 0.0, 0.0), canal + v(s * bone.transverse, 0.0, -0.004), 0.0035), Tissue::SpongyBone);
        }
    }
    for (k, pair) in bones.windows(2).enumerate() {
        b.name(Kind::Cartilage, format!("{}/{} disc", vertebra_name(k), vertebra_name(k + 1)));
        let (upper, lower) = (&pair[0], &pair[1]);
        let (top, bottom) = (upper.y - upper.half_height, lower.y + lower.half_height);
        let y = (top + bottom) * 0.5;
        let radii = v((upper.width + lower.width) * 0.47, (top - bottom) * 0.5 + 0.002, (upper.depth + lower.depth) * 0.47);
        b.part(Form::ellipsoid(v(0.0, y, spine_z(y)), radii), Tissue::Disc);
    }
    // L5 to the sacrum, the sacrum tipped forward at the top, the tailbone
    b.name(Kind::Cartilage, "L5/S1 disc");
    b.part(Form::ellipsoid(v(0.0, 1.033, -0.028), v(0.023, 0.005, 0.017)), Tissue::Disc);
    b.name(Kind::Bone, "sacrum");
    b.role(Role::Pelvis);
    b.part(Form::Ellipsoid { center: v(0.0, 0.98, -0.06), radii: v(0.045, 0.06, 0.018), rotation: Quat::from_rotation_x(0.6) }, Tissue::SpongyBone);
    b.name(Kind::Bone, "tailbone");
    b.part(Form::capsule(v(0.0, 0.925, -0.088), v(0.0, 0.9, -0.08), 0.005), Tissue::SpongyBone);
}

/// Per rib, 1 to 12: half-width at its widest, how far its front end drops below its back end, and
/// where its front end is (x, z). Ribs 11 and 12 float, so theirs is just where they stop.
const RIB_WIDTH: [f32; 12] = [0.06, 0.085, 0.1, 0.11, 0.117, 0.122, 0.125, 0.126, 0.125, 0.12, 0.11, 0.092];
const RIB_DROP: [f32; 12] = [0.03, 0.04, 0.05, 0.06, 0.07, 0.075, 0.08, 0.085, 0.09, 0.09, 0.06, 0.05];
const RIB_FRONT: [(f32, f32); 12] =
    [(0.04, 0.045), (0.055, 0.06), (0.06, 0.07), (0.065, 0.078), (0.07, 0.082), (0.075, 0.083), (0.08, 0.075), (0.085, 0.068), (0.095, 0.056), (0.105, 0.04), (0.12, -0.035), (0.1, -0.06)];
/// Where the costal cartilage of each of ribs 1 to 10 ends: on the sternum for the true ribs, on the
/// cartilage above for 8 to 10.
const RIB_CARTILAGE: [(f32, f32, f32); 10] = [
    (0.014, 1.425, 0.068),
    (0.014, 1.395, 0.072),
    (0.013, 1.37, 0.075),
    (0.013, 1.35, 0.077),
    (0.013, 1.33, 0.08),
    (0.012, 1.31, 0.082),
    (0.01, 1.295, 0.084),
    (0.05, 1.27, 0.078),
    (0.065, 1.245, 0.07),
    (0.08, 1.222, 0.06),
];

fn chest_wall(b: &mut Builder) {
    // sternum: the manubrium, the body leaning back at the top, the xiphoid
    b.name(Kind::Bone, "sternum");
    b.role(Role::Rib);
    b.part(Form::ellipsoid(v(0.0, 1.405, 0.07), v(0.024, 0.022, 0.0065)), Tissue::SpongyBone);
    b.part(Form::Ellipsoid { center: v(0.0, 1.34, 0.08), radii: v(0.015, 0.046, 0.006), rotation: Quat::from_rotation_x(-0.12) }, Tissue::SpongyBone);
    b.part(Form::Cone { a: v(0.0, 1.293, 0.084), b: v(0.0, 1.255, 0.082), ra: 0.006, rb: 0.003 }, Tissue::Cartilage);

    let thoracic = &vertebrae()[6..18];
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        b.name(Kind::Bone, sided_name(s, "collarbone"));
        b.tube(&sided(s, &[(0.022, 1.432, 0.058), (0.07, 1.44, 0.052), (0.12, 1.446, 0.032), (0.16, 1.448, 0.003)]), 0.0055, Tissue::SpongyBone);

        for (k, bone) in thoracic.iter().enumerate() {
            b.name(Kind::Bone, sided_name(s, &format!("rib {}", k + 1)));
            b.role(Role::Rib);
            let canal_z = bone.canal_center().z;
            let (width, drop) = (RIB_WIDTH[k], RIB_DROP[k]);
            let (front_x, front_z) = RIB_FRONT[k];
            // from its head on the side of the vertebra, out along the transverse process, back
            // round the angle, then round the side and forward
            let mut rib = vec![
                m(bone.width + 0.002, bone.y, bone.body().z - bone.depth * 0.5),
                m(bone.transverse, bone.y - 0.003, canal_z - 0.002),
                m(width * 0.62, bone.y - drop * 0.2, canal_z - 0.004),
            ];
            if k < 10 {
                rib.extend([m(width, bone.y - drop * 0.5, -0.01), m(width * 0.85, bone.y - drop * 0.78, front_z * 0.6 + 0.01), m(front_x, bone.y - drop, front_z)]);
            } else {
                rib.push(m(front_x, bone.y - drop, front_z));
            }
            let radius = match k {
                0 => 0.006,
                10 | 11 => 0.0045,
                _ => 0.0055,
            };
            b.tube(&rib, radius, Tissue::SpongyBone);
            if let Some(&(x, y, z)) = RIB_CARTILAGE.get(k) {
                b.part(Form::capsule(m(front_x, bone.y - drop, front_z), m(x, y, z), 0.005), Tissue::Cartilage);
            }
        }

        // shoulder blade lying on the back of the ribs, its spine and socket, the head of the humerus
        b.name(Kind::Bone, sided_name(s, "shoulder blade"));
        b.part(Form::Ellipsoid { center: m(0.09, 1.36, -0.078), radii: v(0.048, 0.07, 0.005), rotation: Quat::from_rotation_y(-s * 0.45) }, Tissue::SpongyBone);
        b.tube(&sided(s, &[(0.045, 1.405, -0.088), (0.12, 1.425, -0.07), (0.16, 1.44, -0.03), (0.165, 1.445, -0.005)]), 0.005, Tissue::SpongyBone);
        b.part(Form::capsule(m(0.13, 1.41, -0.035), m(0.152, 1.415, -0.012), 0.01), Tissue::SpongyBone);
        // a woman's is smaller even for her height: 42.1 mm across against a man's 49.0 in 237 skeletons (Milner and
        // Boldsen 2012), 0.86 of his where she's 0.93 of his height (ANSUR II)
        let head = if b.build.sex == Sex::Female { 0.86 / 0.93 } else { 1.0 };
        b.name(Kind::Bone, sided_name(s, "humerus"));
        b.role(Role::Humerus(s));
        b.part(Form::sphere(m(0.178, 1.415, 0.0), 0.022 * head), Tissue::SpongyBone);
        b.name(Kind::Joint, sided_name(s, "shoulder"));
        b.part(Form::sphere(m(0.178, 1.415, 0.0), 0.0245 * head), Tissue::Cartilage);
    }
}

fn hips(b: &mut Builder) {
    // A woman's pelvis is wider and shallower: the wings flare further out, and the outlet is broader, 124 mm between
    // the sitting bones against 104 and an arch under the pubis wider by 19 to 38 degrees (CT pelvimetry; RESEARCH.md,
    // Pelvis). The hip joints are as far apart in both, about 17 cm.
    let female = b.build.sex == Sex::Female;
    let hers = |his: f32, her: f32| if female { her } else { his };
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // head of the femur with its cartilage, sitting in the socket
        b.name(Kind::Bone, sided_name(s, "femur"));
        b.role(Role::Femur(s));
        b.part(Form::sphere(m(0.09, 0.93, 0.0), 0.023), Tissue::SpongyBone);
        b.name(Kind::Joint, sided_name(s, "hip"));
        b.part(Form::sphere(m(0.09, 0.93, 0.0), 0.025), Tissue::Cartilage);
        b.name(Kind::Bone, sided_name(s, "hip bone"));
        b.role(Role::Pelvis);
        b.part(Form::sphere(m(0.09, 0.935, -0.003), 0.035), Tissue::SpongyBone);
        // wing of the ilium, facing forward and in
        b.part(Form::Ellipsoid { center: m(hers(0.085, 0.09), hers(1.04, 1.035), -0.01), radii: v(0.065, hers(0.05, 0.046), 0.008), rotation: Quat::from_rotation_y(-s * hers(0.98, 1.08)) }, Tissue::SpongyBone);
        b.part(Form::capsule(m(0.09, 1.0, -0.02), m(0.09, 0.95, -0.005), 0.018), Tissue::SpongyBone);
        // ischium down to the sitting bone, the pubic rami round to the front
        b.part(Form::capsule(m(0.085, 0.92, -0.02), m(hers(0.06, 0.064), hers(0.87, 0.872), -0.04), 0.012), Tissue::SpongyBone);
        b.part(Form::capsule(m(0.08, 0.94, 0.015), m(0.012, 0.905, 0.055), 0.009), Tissue::SpongyBone);
        b.part(Form::capsule(m(hers(0.015, 0.017), hers(0.89, 0.892), 0.05), m(hers(0.055, 0.062), hers(0.875, 0.874), -0.025), 0.007), Tissue::SpongyBone);
    }
    b.name(Kind::Cartilage, "pubic symphysis");
    b.part(Form::capsule(v(-0.012, 0.905, 0.055), v(0.012, 0.905, 0.055), 0.008), Tissue::Cartilage);
}

fn viscera(b: &mut Builder) {
    // heart: its chambers, then the muscle round them, base up and to the right, apex down, left
    // and forward
    b.name(Kind::Organ, "heart");
    b.role(Role::Heart);
    b.part(Form::Cone { a: v(0.028, 1.318, 0.043), b: v(0.048, 1.296, 0.052), ra: 0.016, rb: 0.006 }, Tissue::ArterialBlood);
    b.part(Form::Cone { a: v(0.0, 1.32, 0.055), b: v(0.035, 1.29, 0.066), ra: 0.012, rb: 0.005 }, Tissue::Blood);
    b.part(Form::sphere(v(-0.012, 1.34, 0.035), 0.016), Tissue::Blood);
    b.part(Form::sphere(v(0.018, 1.352, 0.012), 0.012), Tissue::ArterialBlood);
    // its own arteries run over its surface
    b.vessel("left coronary artery", &[v(0.014, 1.35, 0.0735), v(0.035, 1.32, 0.073), v(0.058, 1.29, 0.0725)], 0.0018, true);
    b.vessel("left coronary artery", &[v(0.014, 1.35, 0.0735), v(0.046, 1.345, 0.052), v(0.058, 1.318, 0.04)], 0.0015, true);
    b.vessel("right coronary artery", &[v(0.005, 1.347, 0.074), v(-0.015, 1.325, 0.065), v(-0.012, 1.306, 0.049), v(0.014, 1.293, 0.04)], 0.0017, true);
    b.name(Kind::Organ, "heart");
    b.part(Form::Cone { a: v(0.012, 1.335, 0.035), b: v(0.058, 1.285, 0.058), ra: 0.042, rb: 0.016 }, Tissue::Heart);

    // great vessels
    b.vessel("aorta", &[v(0.012, 1.345, 0.04), v(0.005, 1.395, 0.04), v(0.005, 1.415, 0.02), v(0.018, 1.418, -0.002), v(0.028, 1.4, -0.02), v(0.028, 1.33, -0.02), v(0.022, 1.25, -0.013), v(0.015, 1.2, -0.002)], 0.012, true);
    b.vessel("aorta", &[v(0.015, 1.2, -0.002), v(0.012, 1.15, 0.005), v(0.01, 1.09, 0.01), v(0.005, 1.075, 0.012)], 0.0095, true);
    b.role(Role::GreatVessel);
    // pulmonary trunk: an artery, but carrying the dark blood to the lungs
    let pulmonary = [v(0.01, 1.335, 0.06), v(0.02, 1.375, 0.045), v(0.04, 1.37, 0.015)];
    b.name(Kind::Artery, "pulmonary trunk");
    b.role(Role::GreatVessel);
    b.tube(&pulmonary, 0.01, Tissue::Blood);
    b.tube(&pulmonary, 0.012, Tissue::Artery);
    b.vessels.push(Vessel { path: pulmonary.to_vec(), radius: 0.012, arterial: true, structure: b.naming });
    b.vessel("superior vena cava", &[v(-0.015, 1.345, 0.035), v(-0.025, 1.38, 0.035), v(-0.02, 1.43, 0.028)], 0.009, false);
    b.role(Role::GreatVessel);
    b.vessel("inferior vena cava", &[v(-0.012, 1.31, 0.03), v(-0.022, 1.24, 0.0), v(-0.022, 1.15, 0.004), v(-0.015, 1.08, 0.008)], 0.011, false);
    b.role(Role::GreatVessel);
    b.vessel("brachiocephalic artery", &[v(0.005, 1.41, 0.035), v(-0.02, 1.445, 0.025)], 0.006, true);
    b.vessel("brachiocephalic vein", &[v(-0.02, 1.43, 0.03), v(0.03, 1.44, 0.028)], 0.006, false);
    // arteries and veins of the arms, from the arch out under the collarbones
    b.vessel("left subclavian artery", &[v(0.015, 1.416, 0.0), v(0.06, 1.445, 0.01), v(0.14, 1.42, 0.02)], 0.0045, true);
    b.vessel("right subclavian artery", &[v(-0.02, 1.445, 0.025), v(-0.06, 1.445, 0.015), v(-0.14, 1.42, 0.02)], 0.0045, true);
    for s in SIDES {
        b.vessel(sided_name(s, "subclavian vein"), &sided(s, &[(0.022, 1.432, 0.03), (0.07, 1.432, 0.03), (0.14, 1.41, 0.025)]), 0.005, false);
        b.vessel(sided_name(s, "pulmonary artery"), &sided(s, &[(0.04, 1.37, 0.015), (0.06, 1.37, 0.005)]), 0.007, true);
    }
    // main bronchi from where the windpipe forks
    for s in SIDES {
        b.name(Kind::Airway, sided_name(s, "bronchus"));
        b.role(Role::Lung(s));
        let bronchus = sided(s, &[(0.0, 1.38, 0.005), (0.04, 1.36, 0.0)]);
        b.tube(&bronchus, 0.005, Tissue::Air);
        b.tube(&bronchus, 0.0068, Tissue::Airway);
    }

    // the sac the heart's in, what's left of the thymus over it, and the arteries behind the breastbone
    b.name(Kind::Other, "pericardium");
    b.part(Form::Cone { a: v(0.012, 1.335, 0.035), b: v(0.058, 1.285, 0.058), ra: 0.0445, rb: 0.0185 }, Tissue::Fat);
    b.name(Kind::Organ, "thymus");
    b.part(Form::ellipsoid(v(0.0, 1.39, 0.062), v(0.02, 0.026, 0.007)), Tissue::Thyroid);
    for s in SIDES {
        b.vessel(sided_name(s, "internal thoracic artery"), &sided(s, &[(0.03, 1.435, 0.035), (0.018, 1.37, 0.074), (0.018, 1.27, 0.084)]), 0.0014, true);
    }

    // what the aorta feeds in the belly, the vein back from the bowel, and the bile duct
    b.vessel("celiac artery", &[v(0.015, 1.207, 0.004), v(0.01, 1.2, 0.02)], 0.0035, true);
    b.vessel("hepatic artery", &[v(0.01, 1.2, 0.02), v(-0.025, 1.198, 0.03), v(-0.055, 1.215, 0.032)], 0.0025, true);
    b.vessel("splenic artery", &[v(0.01, 1.2, 0.02), v(0.045, 1.197, 0.004), v(0.085, 1.212, -0.03)], 0.0027, true);
    b.vessel("superior mesenteric artery", &[v(0.013, 1.185, 0.004), v(0.01, 1.15, 0.022), v(0.0, 1.1, 0.03), v(-0.02, 1.045, 0.03)], 0.003, true);
    b.vessel("superior mesenteric vein", &[v(-0.025, 1.19, 0.02), v(-0.006, 1.14, 0.026), v(-0.012, 1.085, 0.032), v(-0.03, 1.04, 0.032)], 0.0042, false);
    b.vessel("inferior mesenteric artery", &[v(0.011, 1.11, 0.016), v(0.04, 1.07, 0.016), v(0.05, 1.0, 0.02)], 0.002, true);
    b.name(Kind::Organ, "bile duct");
    b.tube(&[v(-0.048, 1.208, 0.048), v(-0.034, 1.185, 0.028), v(-0.044, 1.15, 0.022)], 0.0028, Tissue::Gallbladder);

    // upper abdomen: gallbladder, veins inside the liver, the liver, stomach, duodenum, spleen,
    // pancreas, kidneys in their fat
    b.name(Kind::Organ, "gallbladder");
    b.part(Form::Ellipsoid { center: v(-0.05, 1.19, 0.065), radii: v(0.013, 0.028, 0.013), rotation: Quat::from_rotation_x(-0.4) }, Tissue::Gallbladder);
    b.vessel("hepatic veins", &[v(-0.022, 1.27, 0.0), v(-0.07, 1.25, 0.03)], 0.005, false);
    b.vessel("hepatic veins", &[v(-0.022, 1.27, 0.0), v(-0.035, 1.24, 0.048)], 0.004, false);
    b.vessel("portal vein", &[v(-0.025, 1.19, 0.02), v(-0.06, 1.22, 0.025)], 0.006, false);
    b.name(Kind::Organ, "liver");
    b.part(Form::ellipsoid(v(-0.055, 1.235, 0.015), v(0.07, 0.065, 0.07)), Tissue::Liver);
    b.part(Form::Cone { a: v(-0.01, 1.255, 0.04), b: v(0.065, 1.27, 0.045), ra: 0.04, rb: 0.014 }, Tissue::Liver);
    b.name(Kind::Organ, "stomach");
    b.part(Form::sphere(v(0.06, 1.27, -0.005), 0.038), Tissue::Stomach);
    b.part(Form::Cone { a: v(0.065, 1.245, 0.012), b: v(0.04, 1.17, 0.045), ra: 0.036, rb: 0.028 }, Tissue::Stomach);
    b.part(Form::Cone { a: v(0.035, 1.16, 0.048), b: v(-0.02, 1.17, 0.045), ra: 0.024, rb: 0.014 }, Tissue::Stomach);
    b.name(Kind::Organ, "duodenum");
    b.tube(&[v(-0.02, 1.17, 0.045), v(-0.045, 1.165, 0.025), v(-0.048, 1.12, 0.02), v(-0.02, 1.105, 0.015), v(0.015, 1.115, 0.01)], 0.012, Tissue::Stomach);
    b.name(Kind::Organ, "spleen");
    b.part(Form::ellipsoid(v(0.095, 1.22, -0.045), v(0.022, 0.05, 0.032)), Tissue::Spleen);
    b.name(Kind::Organ, "pancreas");
    b.part(Form::Cone { a: v(-0.03, 1.14, 0.02), b: v(0.005, 1.165, 0.025), ra: 0.015, rb: 0.011 }, Tissue::Pancreas);
    b.tube(&[v(0.005, 1.165, 0.025), v(0.045, 1.18, 0.0), v(0.08, 1.195, -0.025)], 0.009, Tissue::Pancreas);
    for (s, y) in [(1.0f32, 1.175), (-1.0, 1.145)] {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // long axis leaning in at the top, the hilum turned forward and in
        let rotation = Quat::from_rotation_y(s * 0.5) * Quat::from_rotation_z(s * 0.25);
        b.vessel(sided_name(s, "renal artery"), &[m(0.012, y, 0.008), m(0.05, y, -0.028)], 0.003, true);
        b.vessel(sided_name(s, "renal vein"), &[m(0.022, y - 0.01, 0.006), m(0.05, y - 0.008, -0.025)], 0.0035, false);
        b.name(Kind::Organ, sided_name(s, "kidney"));
        b.part(Form::Ellipsoid { center: m(0.072, y, -0.038), radii: v(0.028, 0.055, 0.02), rotation }, Tissue::Kidney);
        b.part(Form::Ellipsoid { center: m(0.072, y, -0.038), radii: v(0.04, 0.066, 0.031), rotation }, Tissue::Fat);
        b.name(Kind::Organ, sided_name(s, "adrenal gland"));
        b.part(Form::ellipsoid(m(0.052, y + 0.054, -0.034), v(0.013, 0.012, 0.005)), Tissue::Thyroid);
        b.name(Kind::Organ, sided_name(s, "ureter"));
        b.tube(&sided(s, &[(0.06, y - 0.03, -0.025), (0.05, 1.05, -0.015), (0.045, 0.97, 0.0), (0.025, 0.94, 0.03)]), 0.0025, Tissue::Esophagus);
    }

    // lower abdomen: the colon framing it, the bladder, the apron of fat over the small intestine
    let colon = [
        v(-0.085, 1.02, 0.035),
        v(-0.095, 1.1, 0.01),
        v(-0.085, 1.165, 0.03),
        v(-0.04, 1.135, 0.058),
        v(0.02, 1.13, 0.058),
        v(0.08, 1.175, 0.03),
        v(0.098, 1.12, -0.005),
        v(0.095, 1.04, 0.0),
        v(0.06, 0.985, 0.035),
        v(0.01, 0.975, 0.01),
        v(0.0, 0.94, -0.045),
        v(0.0, 0.9, -0.045),
    ];
    b.name(Kind::Organ, "colon");
    b.tube(&colon, 0.02, Tissue::Colon);
    b.name(Kind::Organ, "appendix");
    b.tube(&[v(-0.085, 1.0, 0.035), v(-0.076, 0.984, 0.032), v(-0.06, 0.977, 0.027)], 0.0035, Tissue::Colon);
    b.name(Kind::Organ, "prostate");
    if b.build.sex == Sex::Male {
        b.part(Form::ellipsoid(v(0.0, 0.9, 0.024), v(0.018, 0.013, 0.014)), Tissue::Thyroid);
    }
    b.name(Kind::Organ, "bladder");
    b.part(Form::sphere(v(0.0, 0.935, 0.042), 0.028), Tissue::Bladder);
    if b.build.sex == Sex::Female {
        pelvic_organs(b);
    }
    b.name(Kind::Other, "omentum");
    b.part(Form::ellipsoid(v(0.0, 1.08, 0.07), v(0.095, 0.06, 0.01)), Tissue::Fat);
    b.name(Kind::Organ, "small intestine");
    b.part(Form::ellipsoid(v(0.0, 1.06, 0.03), v(0.085, 0.07, 0.045)), Tissue::Gut);

    // muscles of the back and of the back wall of the abdomen, as thick as the build's muscle and as a woman's back is
    let k = MUSCLE_SCALE[b.build.muscle.min(Build::MUSCLE_STEPS - 1) as usize] * sex_scale(b.build.sex, Region::Back);
    for s in SIDES {
        b.name(Kind::Muscle, sided_name(s, "psoas"));
        b.tube(&sided(s, &[(0.025, 1.2, -0.025), (0.04, 1.1, -0.02), (0.055, 1.0, 0.0), (0.07, 0.93, 0.035)]), 0.018 * k, Tissue::Muscle);
        b.name(Kind::Muscle, sided_name(s, "quadratus lumborum"));
        b.part(Form::capsule(v(s * 0.06, 1.21, -0.07), v(s * 0.07, 1.08, -0.06), 0.012 * k), Tissue::Muscle);
        b.name(Kind::Muscle, sided_name(s, "erector spinae"));
        b.tube(&sided(s, &[(0.035, 1.44, -0.07), (0.035, 1.3, -0.08), (0.035, 1.12, -0.07), (0.035, 1.02, -0.07)]), 0.025 * k, Tissue::Muscle);
    }

    // fat behind the abdomen round the great vessels; in front of it, loops of small intestine fill
    // the rest of the abdomen under the two domes of the diaphragm; the diaphragm over them; fat in
    // the pelvis
    b.name(Kind::Other, "retroperitoneal fat");
    b.part(Form::ellipsoid(v(0.0, 1.12, -0.045), v(0.1, 0.11, 0.03)), Tissue::Fat);
    let domes = [(v(-0.05, 1.15, -0.005), v(0.08, 0.14, 0.078)), (v(0.05, 1.15, -0.005), v(0.075, 0.125, 0.078))];
    b.name(Kind::Organ, "small intestine");
    for (center, radii) in domes {
        b.part(Form::ellipsoid(center, radii), Tissue::Gut);
    }
    b.name(Kind::Muscle, "diaphragm");
    for (center, radii) in domes {
        b.part(Form::ellipsoid(center, radii + Vec3::splat(0.005)), Tissue::Muscle);
    }
    b.name(Kind::Other, "pelvic fat");
    b.part(Form::ellipsoid(v(0.0, 0.95, 0.0), v(0.065, 0.055, 0.06)), Tissue::Fat);

    // lungs fill what's left of the chest, then fat round the heart and great vessels
    for (s, center, radii) in [(1.0, v(0.076, 1.33, -0.005), v(0.04, 0.12, 0.068)), (-1.0, v(-0.077, 1.335, -0.002), v(0.043, 0.115, 0.07))] {
        b.name(Kind::Organ, sided_name(s, "lung"));
        b.role(Role::Lung(s));
        b.part(Form::ellipsoid(center, radii), Tissue::Lung);
    }
    b.name(Kind::Other, "mediastinal fat");
    b.part(Form::ellipsoid(v(0.0, 1.37, 0.03), v(0.04, 0.07, 0.05)), Tissue::Fat);
}

/// What a woman's pelvis holds besides the bladder and bowel. The womb is a flattened pear about 7.5 by 5 by 2.5 cm,
/// tipped forward over the bladder from its neck, the cervix, which opens into the top of the vagina; the vagina runs
/// down and forward 7 to 9 cm to its opening, with the urethra, 4 cm long, in front of it. The ovaries, 3 by 2 by
/// 1.5 cm, lie either side, joined to the womb's upper corners by the uterine tubes. Usual adult sizes.
fn pelvic_organs(b: &mut Builder) {
    let (cervix, isthmus, fundus) = (v(0.0, 0.925, -0.012), v(0.0, 0.948, 0.008), v(0.0, 0.993, 0.047));
    let along = (fundus - isthmus).normalize();
    b.name(Kind::Organ, "uterus");
    b.part(Form::Ellipsoid { center: (isthmus + fundus) * 0.5, radii: v(0.025, 0.031, 0.0125), rotation: Quat::from_rotation_arc(Vec3::Y, along) }, Tissue::Uterus);
    b.part(Form::capsule(cervix, isthmus, 0.0125), Tissue::Uterus);
    for (s, ovary, tube) in [(1.0, "left ovary", "left uterine tube"), (-1.0, "right ovary", "right uterine tube")] {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        b.name(Kind::Organ, ovary);
        b.part(Form::Ellipsoid { center: m(0.048, 0.97, 0.012), radii: v(0.0075, 0.015, 0.01), rotation: Quat::from_rotation_z(s * 0.4) }, Tissue::Ovary);
        b.name(Kind::Organ, tube);
        b.tube(&sided(s, &[(0.02, 0.988, 0.04), (0.04, 0.995, 0.035), (0.058, 0.987, 0.022), (0.056, 0.975, 0.008)]), 0.0035, Tissue::Esophagus);
    }
    b.name(Kind::Organ, "vagina");
    b.tube(&[v(0.0, 0.874, 0.03), v(0.0, 0.888, 0.016), v(0.0, 0.906, 0.0), cervix], 0.0095, Tissue::Esophagus);
    b.name(Kind::Organ, "urethra");
    b.tube(&[v(0.0, 0.91, 0.032), v(0.0, 0.888, 0.042), v(0.0, 0.874, 0.05)], 0.003, Tissue::Bladder);
    // each uterine artery comes in from the internal iliac at the level of the cervix and climbs the womb's side
    for (s, name) in [(1.0, "left uterine artery"), (-1.0, "right uterine artery")] {
        b.vessel(name, &sided(s, &[(0.055, 1.01, -0.03), (0.045, 0.96, -0.01), (0.022, 0.946, 0.004), (0.026, 0.972, 0.024)]), 0.0014, true);
    }
}

/// Breasts' glands, and the genitals' insides and vessels. Every build names them (see `SEXED`); only those that have
/// them give them a shape.
fn sexed(b: &mut Builder) {
    let female = b.build.sex == Sex::Female;
    for (s, name) in [(1.0, "left breast"), (-1.0, "right breast")] {
        b.name(Kind::Organ, name);
        if female {
            // the gland is a cone of lobes behind the nipple; the rest of the breast is fat (see `extra_fat`), which a
            // fatter build has more of while the gland stays much the same (Nayeem et al. 2014)
            let (center, _, turn) = breast(&b.build, s);
            b.part(Form::Ellipsoid { center: center + turn * Vec3::Z * 0.01, radii: v(0.032, 0.03, 0.024), rotation: turn }, Tissue::Gland);
        }
    }
    if !b.build.genitals {
        return;
    }
    // the internal pudendal artery leaves the pelvis behind the hip bone and runs forward under the pubic arch to
    // the genitals: 2.4 mm across where it starts and 1.5 where it divides (Selvaggi et al. 2022)
    for (s, name) in [(1.0, "left internal pudendal artery"), (-1.0, "right internal pudendal artery")] {
        b.vessel(name, &sided(s, &[(0.05, 1.02, -0.04), (0.06, 0.94, -0.05), (0.055, 0.89, -0.035), (0.04, 0.872, 0.0), (0.02, 0.874, 0.04), (0.007, 0.879, 0.064)]), 0.001, true);
    }
    if female {
        vulva(b);
    } else {
        penis_and_testes(b);
    }
}

/// Inside the vulva: the clitoris, a glans 5 by 7 mm (Kreklau et al. 2018) on a body that turns back into two crura
/// along the pubic arch, all erectile; the vestibular bulbs either side of the opening of the vagina.
fn vulva(b: &mut Builder) {
    b.name(Kind::Organ, "clitoris");
    b.part(Form::ellipsoid(v(0.0, 0.879, 0.064), v(0.0024, 0.0035, 0.0028)), Tissue::Erectile);
    b.tube(&[v(0.0, 0.88, 0.061), v(0.0, 0.894, 0.05)], 0.0035, Tissue::Erectile);
    for s in SIDES {
        b.tube(&sided(s, &[(0.0, 0.894, 0.05), (0.02, 0.882, 0.025), (0.038, 0.874, 0.0)]), 0.0032, Tissue::Erectile);
    }
    for (s, name) in [(1.0, "left vestibular bulb"), (-1.0, "right vestibular bulb")] {
        b.name(Kind::Organ, name);
        b.part(Form::Ellipsoid { center: v(s * 0.011, 0.868, 0.034), radii: v(0.005, 0.007, 0.016), rotation: Quat::from_rotation_x(-0.5) }, Tissue::Erectile);
    }
}

/// Inside the penis: the urethra in the corpus spongiosum, which swells into the bulb at the root and the glans at the
/// tip, and the two corpora cavernosa over it, which run back as the crura onto the pubic arch, all three in a tough
/// fascia. The testes with the epididymis behind each, in the scrotum's layers, and the spermatic cord up from each
/// to the groin: the vas deferens, the testicular artery from the aorta and the pampiniform plexus of veins round it.
fn penis_and_testes(b: &mut Builder) {
    let (root, tip) = SHAFT;
    let along = (tip - root).normalize();
    // hanging, the corpora cavernosa are in front and the spongiosum behind
    let front = Vec3::NEG_X.cross(along).normalize();
    let shaft = |t: f32, ahead: f32| root.lerp(tip, t) + front * ahead;
    let glans = tip + along * 0.006;
    b.name(Kind::Organ, "urethra");
    b.tube(&[v(0.0, 0.9, 0.024), v(0.0, 0.872, 0.036), v(0.0, 0.874, 0.062), shaft(0.0, -0.0065), shaft(1.0, -0.0065), glans + along * 0.012], 0.0022, Tissue::Bladder);
    b.name(Kind::Organ, "penis");
    b.part(Form::ellipsoid(v(0.0, 0.869, 0.045), v(0.011, 0.009, 0.016)), Tissue::Erectile);
    b.tube(&[v(0.0, 0.872, 0.055), shaft(0.0, -0.0065), shaft(1.0, -0.0065)], 0.0058, Tissue::Erectile);
    b.part(Form::Ellipsoid { center: glans, radii: v(0.0136, 0.0147, 0.0138), rotation: Quat::from_rotation_arc(Vec3::NEG_Y, along) }, Tissue::Erectile);
    for s in SIDES {
        let side = Vec3::X * s * 0.0062;
        b.tube(&[v(s * 0.036, 0.874, 0.004), v(s * 0.012, 0.879, 0.048), shaft(0.0, 0.0035) + side, shaft(1.0, 0.0035) + side], 0.0064, Tissue::Erectile);
    }
    b.part(Form::capsule(root, tip, SHAFT_RADIUS - 0.0016), Tissue::Tendon);
    for ((middle, radii), (s, testis)) in TESTES.into_iter().zip([(1.0, "left testis"), (-1.0, "right testis")]) {
        b.name(Kind::Organ, testis);
        b.part(Form::ellipsoid(middle, radii), Tissue::Testis);
        b.part(Form::capsule(middle + v(s * 0.003, 0.018, -0.01), middle + v(s * 0.002, -0.013, -0.01), 0.0035), Tissue::Testis);
    }
    b.name(Kind::Other, "scrotum");
    for (middle, radii) in TESTES {
        b.part(Form::ellipsoid(middle, radii + Vec3::splat(SCROTUM - 0.0016)), Tissue::Tendon);
    }
    b.part(Form::ellipsoid(v(0.0, 0.86, 0.05), v(0.0264, 0.0234, 0.0224)), Tissue::Tendon);
    for ((middle, radii), (s, vas, artery, veins)) in TESTES.into_iter().zip([
        (1.0, "left vas deferens", "left testicular artery", "left pampiniform plexus"),
        (-1.0, "right vas deferens", "right testicular artery", "right pampiniform plexus"),
    ]) {
        // up the cord to the ring in the groin, then out through the canal to the deep ring above the hip joint
        let top = middle + Vec3::Y * (radii.y + 0.002);
        let cord = [top, v(s * 0.02, 0.872, 0.056), v(s * 0.026, 0.895, 0.064), v(s * 0.06, 0.95, 0.052)];
        b.name(Kind::Other, vas);
        b.tube(&cord, 0.0015, Tissue::Tendon);
        let behind = |p: Vec3| p - Vec3::Z * 0.004;
        b.vessel(veins, &[behind(cord[3]), behind(cord[2]), behind(cord[1]), behind(cord[0])], 0.0018, false);
        b.vessel(artery, &[v(s * 0.012, 1.13, -0.012), v(s * 0.04, 1.06, -0.02), v(s * 0.055, 0.98, 0.03), cord[3], cord[2], cord[1], cord[0]], 0.0008, true);
    }
    // along the top of the shaft: an artery each side and the deep dorsal vein between
    for (s, name) in [(1.0, "left dorsal artery of the penis"), (-1.0, "right dorsal artery of the penis")] {
        let side = Vec3::X * s * 0.0042;
        b.vessel(name, &[shaft(0.0, 0.0105) + side, shaft(1.0, 0.0105) + side], 0.0007, true);
    }
    b.vessel("deep dorsal vein of the penis", &[shaft(1.0, 0.011), shaft(0.0, 0.011)], 0.0012, false);
}

fn legs(b: &mut Builder) {
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // femur: neck, greater trochanter, shaft angling in to the knee, condyles
        b.name(Kind::Bone, sided_name(s, "femur"));
        b.part(Form::capsule(m(0.09, 0.93, 0.0), m(0.125, 0.905, -0.005), 0.014), Tissue::SpongyBone);
        b.part(Form::sphere(m(0.13, 0.91, -0.01), 0.018), Tissue::SpongyBone);
        b.part(Form::Cone { a: m(0.118, 0.88, -0.003), b: m(0.092, 0.55, 0.005), ra: 0.014, rb: 0.013 }, Tissue::Bone);
        b.part(Form::ellipsoid(m(0.09, 0.515, -0.005), v(0.04, 0.025, 0.03)), Tissue::SpongyBone);
        // kneecap in its tendon, the cartilage and menisci of the knee
        b.name(Kind::Bone, sided_name(s, "kneecap"));
        b.part(Form::ellipsoid(m(0.09, 0.53, 0.035), v(0.02, 0.022, 0.008)), Tissue::SpongyBone);
        b.name(Kind::Tendon, sided_name(s, "patellar tendon"));
        b.role(Role::Quadriceps(s));
        b.part(Form::capsule(m(0.09, 0.505, 0.042), m(0.09, 0.455, 0.035), 0.006), Tissue::Tendon);
        b.name(Kind::Tendon, sided_name(s, "quadriceps tendon"));
        b.role(Role::Quadriceps(s));
        b.part(Form::capsule(m(0.09, 0.58, 0.03), m(0.09, 0.545, 0.036), 0.007), Tissue::Tendon);
        b.name(Kind::Joint, sided_name(s, "knee"));
        b.part(Form::ellipsoid(m(0.09, 0.495, -0.004), v(0.042, 0.009, 0.032)), Tissue::Cartilage);
        // tibia, its front edge just under the skin of the shin, and the fibula outside it
        b.name(Kind::Bone, sided_name(s, "tibia"));
        b.role(Role::Tibia(s));
        b.part(Form::ellipsoid(m(0.09, 0.475, 0.0), v(0.038, 0.02, 0.028)), Tissue::SpongyBone);
        b.part(Form::Cone { a: m(0.088, 0.45, 0.018), b: m(0.085, 0.1, 0.01), ra: 0.013, rb: 0.01 }, Tissue::Bone);
        b.name(Kind::Bone, sided_name(s, "fibula"));
        b.part(Form::Cone { a: m(0.113, 0.46, -0.014), b: m(0.108, 0.08, -0.014), ra: 0.007, rb: 0.006 }, Tissue::Bone);
        // ankle and foot bones, the Achilles tendon
        b.name(Kind::Bone, sided_name(s, "talus"));
        b.part(Form::ellipsoid(m(0.09, 0.055, 0.0), v(0.02, 0.016, 0.028)), Tissue::SpongyBone);
        b.name(Kind::Bone, sided_name(s, "heel bone"));
        b.part(Form::ellipsoid(m(0.09, 0.03, -0.03), v(0.017, 0.022, 0.03)), Tissue::SpongyBone);
        b.name(Kind::Bone, sided_name(s, "foot bones"));
        b.part(Form::ellipsoid(m(0.09, 0.044, 0.035), v(0.021, 0.0115, 0.022)), Tissue::SpongyBone);
        for (i, (root, ..)) in TOES.iter().enumerate() {
            let from = m(0.078 + 0.006 * i as f32, 0.044 - 0.0025 * i as f32, 0.05);
            b.part(Form::Cone { a: from, b: m(root.x, root.y + 0.001, root.z - 0.006), ra: 0.0048, rb: if i == 0 { 0.0062 } else { 0.0045 } }, Tissue::SpongyBone);
        }
        for ((root, tip, (ra, _)), name) in TOES.iter().zip(["big", "second", "third", "fourth", "little"]) {
            b.name(Kind::Bone, sided_name(s, &format!("{name} toe")));
            let end = root.lerp(*tip, 0.95);
            b.part(Form::Cone { a: m(root.x, root.y, root.z), b: m(end.x, end.y, end.z), ra: ra * 0.45, rb: ra * 0.33 }, Tissue::SpongyBone);
        }
        b.name(Kind::Tendon, sided_name(s, "Achilles tendon"));
        b.role(Role::Achilles(s));
        b.part(Form::capsule(m(0.09, 0.22, -0.04), m(0.09, 0.045, -0.055), 0.005), Tissue::Tendon);

        // femoral artery and vein down the front and inside of the thigh, behind the knee, then down
        // the back of the calf
        b.vessel(sided_name(s, "femoral artery"), &sided(s, &[(0.04, 1.03, 0.01), (0.07, 0.97, 0.03), (0.085, 0.92, 0.055), (0.075, 0.8, 0.04), (0.07, 0.62, 0.01), (0.09, 0.52, -0.03), (0.088, 0.45, -0.025), (0.085, 0.25, -0.02), (0.08, 0.08, -0.025)]), 0.004, true);
        b.vessel(sided_name(s, "femoral vein"), &sided(s, &[(0.035, 1.03, 0.0), (0.06, 0.97, 0.02), (0.07, 0.92, 0.05), (0.066, 0.8, 0.034), (0.063, 0.62, 0.0), (0.087, 0.52, -0.036), (0.085, 0.45, -0.032), (0.082, 0.25, -0.026)]), 0.005, false);
        // the sciatic nerve down the back of the thigh, splitting above the knee into the tibial
        // nerve down the calf and the common peroneal round the head of the fibula to the shin; the
        // femoral nerve beside the artery
        b.name(Kind::Nerve, sided_name(s, "sciatic nerve"));
        b.role(Role::Sciatic(s));
        b.tube(&sided(s, &[(0.05, 0.97, -0.06), (0.09, 0.88, -0.06), (0.09, 0.65, -0.04), (0.09, 0.55, -0.035)]), 0.006, Tissue::Nerve);
        b.name(Kind::Nerve, sided_name(s, "tibial nerve"));
        b.role(Role::Tibial(s));
        b.tube(&sided(s, &[(0.09, 0.55, -0.035), (0.092, 0.45, -0.032), (0.095, 0.25, -0.022)]), 0.005, Tissue::Nerve);
        b.name(Kind::Nerve, sided_name(s, "common peroneal nerve"));
        b.role(Role::Peroneal(s));
        b.tube(&sided(s, &[(0.09, 0.56, -0.035), (0.112, 0.48, -0.03), (0.122, 0.43, -0.008), (0.112, 0.4, 0.012)]), 0.0035, Tissue::Nerve);
        b.name(Kind::Nerve, sided_name(s, "femoral nerve"));
        b.role(Role::Femoral(s));
        b.tube(&sided(s, &[(0.1, 0.92, 0.05), (0.1, 0.85, 0.045)]), 0.003, Tissue::Nerve);
    }
    // the iliac arteries and veins where the aorta and vena cava split
    for s in SIDES {
        b.vessel(sided_name(s, "iliac artery"), &sided(s, &[(0.005, 1.075, 0.012), (0.04, 1.03, 0.01)]), 0.0055, true);
        b.vessel(sided_name(s, "iliac vein"), &[v(-0.015, 1.08, 0.008), v(s * 0.035, 1.03, 0.0)], 0.0065, false);
    }
}

fn arms(b: &mut Builder) {
    for s in SIDES {
        let m = |x: f32, y: f32, z: f32| v(s * x, y, z);
        // humerus, then the ulna behind and the radius in front, as the arm hangs palm in
        b.name(Kind::Bone, sided_name(s, "humerus"));
        b.part(Form::Cone { a: m(0.18, 1.39, 0.0), b: m(0.2, 1.18, -0.005), ra: 0.012, rb: 0.011 }, Tissue::Bone);
        b.part(Form::ellipsoid(m(0.2, 1.155, -0.005), v(0.028, 0.014, 0.014)), Tissue::SpongyBone);
        b.part(Form::sphere(m(0.2, 1.155, -0.025), 0.011), Tissue::SpongyBone);
        b.name(Kind::Bone, sided_name(s, "ulna"));
        b.role(Role::Forearm(s));
        b.part(Form::Cone { a: m(0.198, 1.14, -0.015), b: m(0.2, 0.895, -0.012), ra: 0.009, rb: 0.006 }, Tissue::Bone);
        b.name(Kind::Bone, sided_name(s, "radius"));
        b.role(Role::Forearm(s));
        b.part(Form::Cone { a: m(0.2, 1.135, 0.008), b: m(0.2, 0.895, 0.012), ra: 0.007, rb: 0.01 }, Tissue::Bone);
        // wrist, palm and finger bones, thumb
        for (name, form) in [
            ("wrist bones", Form::ellipsoid(m(0.2, 0.87, 0.005), v(0.01, 0.012, 0.025))),
            ("hand bones", Form::ellipsoid(m(0.2, 0.815, 0.004), v(0.008, 0.035, 0.03))),
        ] {
            b.name(Kind::Bone, sided_name(s, name));
            b.role(Role::Hand(s));
            b.part(form, Tissue::SpongyBone);
        }
        b.name(Kind::Bone, sided_name(s, "thumb"));
        b.role(Role::Finger(s));
        b.part(Form::capsule(m(0.196, 0.855, 0.033), m(0.185, 0.778, 0.0585), 0.0048), Tissue::SpongyBone);
        for (f, name) in FINGERS.iter().zip(["index", "middle", "ring", "little"]) {
            b.name(Kind::Bone, sided_name(s, &format!("{name} finger")));
            b.role(Role::Finger(s));
            let end = f.knuckle.lerp(f.tip(), 0.96);
            b.part(Form::Cone { a: m(f.knuckle.x, f.knuckle.y, f.knuckle.z), b: m(end.x, end.y, end.z), ra: 0.0046, rb: 0.003 }, Tissue::SpongyBone);
        }

        // brachial artery and vein down the inside of the arm, splitting at the elbow into the
        // radial and ulnar arteries; the median and ulnar nerves with them, the radial nerve
        // winding round the back of the humerus to the outside of the forearm, and the axillary
        // nerve round its neck to the deltoid
        b.vessel(sided_name(s, "brachial artery"), &sided(s, &[(0.14, 1.42, 0.02), (0.17, 1.36, 0.012), (0.18, 1.2, 0.015), (0.2, 1.15, 0.02), (0.2, 1.1, 0.022), (0.2, 0.9, 0.02)]), 0.0028, true);
        b.vessel(sided_name(s, "ulnar artery"), &sided(s, &[(0.2, 1.12, 0.012), (0.2, 0.9, -0.014)]), 0.002, true);
        b.vessel(sided_name(s, "brachial vein"), &sided(s, &[(0.14, 1.41, 0.012), (0.168, 1.36, 0.0), (0.18, 1.2, 0.006)]), 0.0032, false);
        b.name(Kind::Nerve, sided_name(s, "median nerve"));
        b.role(Role::Median(s));
        b.tube(&sided(s, &[(0.15, 1.41, 0.005), (0.172, 1.36, 0.004), (0.19, 1.17, 0.01), (0.2, 0.9, 0.006)]), 0.0025, Tissue::Nerve);
        b.name(Kind::Nerve, sided_name(s, "ulnar nerve"));
        b.role(Role::Ulnar(s));
        b.tube(&sided(s, &[(0.165, 1.33, -0.012), (0.185, 1.16, -0.022), (0.2, 0.9, -0.008)]), 0.0022, Tissue::Nerve);
        b.name(Kind::Nerve, sided_name(s, "radial nerve"));
        b.role(Role::Radial(s));
        b.tube(&sided(s, &[(0.15, 1.4, -0.01), (0.19, 1.3, -0.025), (0.21, 1.2, -0.005), (0.215, 1.12, 0.008), (0.21, 0.92, 0.01)]), 0.0022, Tissue::Nerve);
        b.name(Kind::Nerve, sided_name(s, "axillary nerve"));
        b.role(Role::Axillary(s));
        b.tube(&sided(s, &[(0.15, 1.4, -0.012), (0.175, 1.375, -0.03), (0.2, 1.37, -0.01)]), 0.0015, Tissue::Nerve);
    }
}

/// Structures that aren't parts of their own: the skin of each segment, the muscle groups, which fill whatever the parts
/// leave under the fat, and the joints, by `human::joint_specs` order.
fn muscles_and_joints(b: &mut Builder) {
    for segment in SEGMENTS {
        b.name(Kind::Skin, format!("skin of the {segment}"));
    }
    for name in ["neck muscles", "back muscles", "abdominal muscles", "chest muscles", "buttocks"] {
        b.name(Kind::Muscle, name);
    }
    for s in SIDES {
        for name in ["quadriceps", "hamstrings", "calf muscles", "shin muscles", "deltoid", "biceps", "triceps", "forearm flexors", "forearm extensors", "hand muscles", "foot muscles"] {
            b.name(Kind::Muscle, sided_name(s, name));
        }
    }
    for name in JOINTS {
        b.name(Kind::Joint, name);
    }
}

/// What each of `human::skeleton`'s segments is called, in its order.
pub(crate) const SEGMENTS: [&str; 16] = [
    "pelvis",
    "belly",
    "chest",
    "head and neck",
    "left thigh",
    "left shin",
    "left foot",
    "left upper arm",
    "left forearm",
    "left hand",
    "right thigh",
    "right shin",
    "right foot",
    "right upper arm",
    "right forearm",
    "right hand",
];

/// The name of each of `human::joint_specs`, in its order.
pub const JOINTS: [&str; 15] = [
    "neck",
    "middle of the back",
    "small of the back",
    "left hip",
    "left knee",
    "left ankle",
    "left shoulder",
    "left elbow",
    "left wrist",
    "right hip",
    "right knee",
    "right ankle",
    "right shoulder",
    "right elbow",
    "right wrist",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Points round the surface of a form, to check it against the skin.
    fn surface_points(form: &Form) -> Vec<Vec3> {
        let directions: Vec<Vec3> = (0..26)
            .map(|k| v((k % 3) as f32 - 1.0, (k / 3 % 3) as f32 - 1.0, (k / 9) as f32 - 1.0))
            .chain([v(1.0, 1.0, 1.0)])
            .filter(|d| *d != Vec3::ZERO)
            .map(Vec3::normalize)
            .collect();
        match *form {
            Form::Cone { a, b, ra, rb } => (0..=4).flat_map(|t| directions.iter().map(move |d| a.lerp(b, t as f32 / 4.0) + *d * mix(ra, rb, t as f32 / 4.0))).collect(),
            Form::Ellipsoid { center, radii, rotation } => directions.iter().map(|d| center + rotation * (*d * radii)).collect(),
        }
    }

    /// Builds at the ends of every range: either sex with and without genitals, the leanest and the fattest, the
    /// slightest and the most muscled.
    fn builds() -> Vec<Build> {
        let mut all = Vec::new();
        for sex in [Sex::Male, Sex::Female] {
            for genitals in [false, true] {
                for (fat, muscle) in [(1, 1), (0, 0), (0, 3), (4, 0), (4, 3), (2, 2)] {
                    all.push(Build { sex, genitals, fat, muscle });
                }
            }
        }
        all
    }

    #[test]
    fn everything_inside_is_under_the_skin() {
        let mut out = Vec::new();
        for build in builds() {
            let insides = human(&build);
            let anatomy = &insides.anatomy;
            for (i, (form, tissue)) in anatomy.parts.iter().enumerate() {
                let shallowest = surface_points(form).into_iter().map(|p| (anatomy.depth(p), p)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                // the leanest and slightest man has skin only 0.9 mm over his Adam's apple, which is how it is
                let least = if build == Build::MAN { 0.001 } else { 0.0005 };
                if shallowest.0 < least {
                    let name = &insides.structures[insides.owners[i]].name;
                    out.push(format!("{build:?}: part {i} ({tissue:?}, {name}) is {:.1} mm under the skin at {:.3}", shallowest.0 * 1000.0, shallowest.1));
                }
            }
        }
        assert!(out.is_empty(), "{} parts break the skin:\n{}", out.len(), out.join("\n"));
    }

    #[test]
    fn every_build_names_the_same_structures_in_the_same_order() {
        let man: Vec<String> = human(&Build::MAN).structures.into_iter().map(|s| s.name).collect();
        for build in builds() {
            let names: Vec<String> = human(&build).structures.into_iter().map(|s| s.name).collect();
            assert_eq!(names, man, "{build:?}");
        }
    }

    #[test]
    fn a_woman_has_her_own_organs_and_genitals_only_when_asked_for() {
        let has = |build: Build, name: &str| {
            let insides = human(&build);
            let s = insides.structures.iter().position(|s| s.name == name).unwrap();
            insides.owners.contains(&s)
        };
        let woman = Build { sex: Sex::Female, ..Build::MAN };
        for name in ["uterus", "left ovary", "vagina", "left breast"] {
            assert!(has(woman, name) && !has(Build::MAN, name), "{name}");
        }
        assert!(!has(woman, "prostate") && has(Build::MAN, "prostate"));
        assert!(!has(woman, "clitoris") && has(Build { genitals: true, ..woman }, "clitoris"));
        assert!(!has(Build::MAN, "penis") && has(Build { genitals: true, ..Build::MAN }, "left testis"));
        // her breast is its gland behind the nipple with fat round it, and the penis has no fat under its skin
        let at = |build: Build, p: Vec3| human(&build).anatomy.tissue_at(p);
        let (center, _, turn) = breast(&woman, 1.0);
        assert_eq!(at(woman, center + turn * v(0.04, -0.01, 0.01)), Tissue::Fat);
        assert_eq!(at(woman, center + turn * Vec3::Z * 0.01), Tissue::Gland);
        let middle = (SHAFT.0 + SHAFT.1) * 0.5;
        assert_ne!(at(Build { genitals: true, ..Build::MAN }, middle + Vec3::Z * (SHAFT_RADIUS - 0.004)), Tissue::Fat);
    }

    #[test]
    fn todays_man_is_the_build_he_always_was() {
        // fat 1, muscle 1, no genitals: nothing about him moves, so his skin, cells and pictures don't either
        let anatomy = human(&Build::MAN).anatomy;
        assert!(anatomy.fat.is_empty());
        assert_eq!(anatomy.tissue_at(v(0.04, 0.95, 0.0)), Tissue::Fat);
    }

    #[test]
    fn every_part_belongs_to_a_named_structure() {
        let insides = human(&Build::MAN);
        assert_eq!(insides.owners.len(), insides.anatomy.parts.len());
        let name_at = |x: f32, y: f32, z: f32| {
            let i = insides.anatomy.parts.iter().position(|(form, _)| form.distance(v(x, y, z)) < 0.0)?;
            Some(insides.structures[insides.owners[i]].name.as_str())
        };
        assert_eq!(name_at(0.105, 0.7, 0.0), Some("left femur"));
        assert_eq!(name_at(-0.105, 0.7, 0.0), Some("right femur"));
        assert_eq!(name_at(0.0, 1.69, 0.0), Some("cerebrum"));
        assert_eq!(name_at(-0.06, 1.23, 0.02), Some("liver"));
        assert_eq!(name_at(0.0, 1.309, spine_z(1.309)), Some("T8 vertebra"));
        for name in ["spinal cord at C1", "spinal cord at C4", "spinal cord at L1", "aorta", "left rib 5", "right Achilles tendon", "left common peroneal nerve", "right radial nerve", "left knee"] {
            assert!(insides.structures.iter().any(|s| s.name == name), "no {name}");
        }
        let mut names: Vec<&str> = insides.structures.iter().map(|s| s.name.as_str()).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "two structures share a name");
    }

    #[test]
    fn landmarks_are_what_they_should_be() {
        let anatomy = human(&Build::MAN).anatomy;
        let at = |x: f32, y: f32, z: f32| anatomy.tissue_at(v(x, y, z));
        assert_eq!(at(0.0, 1.69, 0.0), Tissue::Brain);
        assert_eq!(at(0.032, 1.64, 0.069), Tissue::Eye);
        assert_eq!(at(0.025, 1.318, 0.045), Tissue::ArterialBlood);
        assert_eq!(at(-0.06, 1.23, 0.02), Tissue::Liver);
        assert_eq!(at(0.072, 1.175, -0.038), Tissue::Kidney);
        assert_eq!(at(0.09, 1.35, 0.0), Tissue::Lung);
        assert_eq!(at(0.105, 0.7, 0.0), Tissue::Bone);
        assert_eq!(at(0.0, 1.309, spine_z(1.309)), Tissue::SpongyBone);
        assert_eq!(at(0.04, 0.95, 0.0), Tissue::Fat);
        assert_eq!(at(0.09, 0.7, 0.04), Tissue::Muscle);
    }
}
