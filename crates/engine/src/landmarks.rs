//! Where a body's neck, shoulders, waist and the rest are, which is what a garment is cut by. Heights are in the
//! standing 1.75 m frame (y up from the floor), like the outlines in `anatomy`.

use crate::anatomy;
use crate::build::{Build, Sex};
use glam::{Vec2, Vec3};

pub(crate) struct Landmarks {
    /// Top of the neck, and where it meets the collarbones at the centre front; the round of the neck, and how far
    /// back its axis lies.
    pub neck_top: f32,
    pub neck_front: f32,
    pub neck_radius: f32,
    pub neck_z: f32,
    /// The top of the shoulder muscle, and the armpit under it.
    pub shoulder_top: f32,
    pub armpit: f32,
    /// How far the arm's middle is from the centre line, and how much fatter than the man's its radius is.
    pub arm_axis: f32,
    pub arm_extra: f32,
    /// The nipple line, and the rib below the breast where a bra's band lies.
    pub bust: f32,
    pub under_bust: f32,
    /// The narrowest of the trunk.
    pub waist: f32,
    /// The widest of the hips and seat, and the crotch under them.
    pub hip: f32,
    pub crotch: f32,
    pub elbow: f32,
    pub wrist: f32,
    pub knee: f32,
    pub ankle: f32,
    /// The size of the seat where the legs join.
    pub seat_radii: Vec3,
    /// Whether there are breasts for cloth to lie over.
    pub bosom: bool,
    // Where the first five garments end and begin. They were cut by eye before there were landmarks, so each of
    // these is the number it always was.
    pub shirt_hem: f32,
    pub shirt_cuff: f32,
    pub jack_hem: f32,
    pub jack_cuff: f32,
    pub trouser_top: f32,
    pub trouser_hem: f32,
    pub hose_top: f32,
    pub hose_hem: f32,
    pub shoe_top: f32,
    /// A shirt's sleeves swing from this height down, its yoke is held to here, and its collar to this.
    pub sleeve_hold: f32,
    pub yoke: f32,
    pub collar: f32,
    pub sleeve_top: f32,
    pub shirt_body: f32,
}

impl Landmarks {
    /// Where a short sleeve ends: halfway down the upper arm.
    pub fn sleeve_end(&self) -> f32 {
        (self.shoulder_top + self.elbow) / 2.0
    }

    /// A three-quarter sleeve: halfway down the forearm.
    pub fn blouse_cuff(&self) -> f32 {
        (self.elbow + self.wrist) / 2.0
    }

    /// A T-shirt ends between the hip and the crotch.
    pub fn tee_hem(&self) -> f32 {
        (self.hip + self.crotch) / 2.0
    }

    /// A skirt or dress ends five centimeters above the knee.
    pub fn skirt_hem(&self) -> f32 {
        self.knee + 0.05
    }

    /// Ankle socks rise seven centimeters over the ankle.
    pub fn sock_top(&self) -> f32 {
        self.ankle + 0.07
    }

    /// The waistband of underwear lies three centimeters under trousers'.
    pub fn briefs_top(&self) -> f32 {
        self.trouser_top - 0.03
    }

    /// A dress's strap is five centimeters wide, from the neck out.
    pub fn strap_edge(&self) -> f32 {
        self.neck_radius + 0.05
    }

    /// The armhole is an ellipse that has the strap's edge and the shoulder for its inner side and top, the arm's own fatness
    /// added to its size so it goes round a fat arm (the arm's radius at the shoulder is 4.2 cm at fat step 1 and 5.7 at
    /// step 4, 0.5 cm a step): its radii, across and up, and the middle's distance out and height.
    pub fn armhole(&self) -> Vec2 {
        Vec2::new(self.arm_axis - self.strap_edge() + self.arm_extra, (self.shoulder_top - self.armpit) / 2.0 + self.arm_extra)
    }

    pub fn armhole_x(&self) -> f32 {
        self.strap_edge() + self.armhole().x
    }

    pub fn armhole_y(&self) -> f32 {
        self.shoulder_top - self.armhole().y
    }

    /// The 1.75 m man.
    const MAN: Landmarks = Landmarks {
        neck_top: 1.51,
        neck_front: 1.452,
        neck_radius: 0.088,
        neck_z: -0.01,
        shoulder_top: 1.46,
        armpit: 1.32,
        arm_axis: 0.2,
        arm_extra: 0.0,
        bust: 1.35,
        under_bust: 1.28,
        waist: 1.14,
        hip: 0.93,
        crotch: 0.84,
        elbow: 1.15,
        wrist: 0.89,
        knee: 0.505,
        ankle: 0.07,
        seat_radii: Vec3::new(0.158, 0.2, 0.1),
        bosom: false,
        shirt_hem: 0.835,
        shirt_cuff: 0.893,
        jack_hem: 0.74,
        jack_cuff: 1.165,
        trouser_top: 1.015,
        trouser_hem: 0.062,
        hose_top: 1.01,
        hose_hem: 0.075,
        shoe_top: 0.098,
        sleeve_hold: 0.9,
        yoke: 1.3,
        collar: 1.47,
        sleeve_top: 1.4,
        shirt_body: 0.46,
    };

    /// The landmarks of `build`. A woman of the man's height has his heights but for the bust and the folds under her
    /// breasts, a waist 2 cm higher and her hips 3 cm lower, where they're widest (ANSUR II has the waist and shoulders
    /// at the same share of stature in both); her seat is 1.2 cm wider to each side. Fat widens the seat as it widens
    /// her hips and buttocks.
    pub fn of(build: Build) -> Landmarks {
        let mut m = Landmarks::MAN;
        if let Some((bust, fold)) = anatomy::bust(&build) {
            (m.bust, m.under_bust, m.bosom) = (bust, fold, true);
        }
        if build.sex == Sex::Female {
            (m.waist, m.hip) = (1.12, 0.9);
            m.seat_radii.x += 0.012;
        }
        m.arm_extra = (build.fat as f32 - 1.0) * 0.005;
        let (side, behind) = anatomy::seat_growth(&build);
        m.seat_radii += Vec3::new(side, 0.0, behind);
        m
    }
}
