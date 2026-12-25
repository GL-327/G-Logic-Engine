//! What a body is built as. Everything that changes the anatomy is here, so everyone built alike shares one
//! `flesh::Template`. Height isn't: someone taller is the same build scaled.

/// Male or female: the outline, where the fat lies, the pelvis and what's in it, and the genitals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sex {
    #[default]
    Male,
    Female,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Build {
    pub sex: Sex,
    /// External genitals as anatomy, cut and bled from like the rest. Without them, the smooth figure.
    pub genitals: bool,
    /// The fat under the skin, by the bands of body mass index the outlines in RESEARCH.md (Builds) were
    /// measured in: 0 under 20, 1 from 20 to 25, 2 to 30, 3 to 35, 4 over.
    pub fat: u8,
    /// The muscle: 0 slight (ANSUR's 5th percentile), 1 its middle, 2 its 95th, 3 a bodybuilder's.
    pub muscle: u8,
}

impl Build {
    pub const FAT_STEPS: u8 = 5;
    pub const MUSCLE_STEPS: u8 = 4;
    /// The man everyone was before there were builds: lean, middling muscle, smooth. The engine's tests and the
    /// pictures that are compared before and after a change are made on him, so he stays as he is.
    pub const MAN: Build = Build { sex: Sex::Male, genitals: false, fat: 1, muscle: 1 };
    /// Who a man or a woman is until they're chosen otherwise: a man of a normal weight carrying the muscle of
    /// someone who trains, which shows, and a woman of a normal weight and middling muscle, whose shape is a
    /// woman's (see `anatomy::outline`).
    pub const FIT_MAN: Build = Build { sex: Sex::Male, genitals: true, fat: 1, muscle: 2 };
    pub const WOMAN: Build = Build { sex: Sex::Female, genitals: true, fat: 1, muscle: 1 };

    /// What someone of this build weighs at `height`, kg. The middle of its band of body mass index, and more
    /// for more muscle: a bodybuilder carries about 15 kg more muscle than a lifter of his size (Katch et al.
    /// 1980), a fifth of his weight. The steps between are estimates.
    pub fn mass(&self, height: f32) -> f32 {
        let index = [19.0, 22.5, 27.5, 32.5, 37.5][self.fat.min(Self::FAT_STEPS - 1) as usize];
        let muscle = [0.94, 1.0, 1.07, 1.2][self.muscle.min(Self::MUSCLE_STEPS - 1) as usize];
        index * height * height * muscle
    }
}

impl Default for Build {
    fn default() -> Build {
        Build::MAN
    }
}
