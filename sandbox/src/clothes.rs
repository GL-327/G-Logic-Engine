//! `--clothes <dir> [build] [name part]`: every cut alone on someone of `build` (f1, m4:3: sex, fat step, and muscle
//! step if not the middle one; the default is m1) at each fit, front and side, in three colors; close-ups of the armpit,
//! collar and hem; and outfits of several layers. A name part keeps only the pictures with it in their names, and the build is in each
//! picture's. `--clothes <dir> looks [name part]`: people dressed as they are in the shop, each from all round and then close to where
//! clothes are made up: the collar, a cuff, the waist, a knee and the shoes. `--clothes <dir> shop`: some of the shop's people
//! stood in it in two rows, from a meter off, three and ten, and on their way past.

use glengine::glam::Vec3;
use glengine::*;
use std::path::PathBuf;
use std::f32::consts::FRAC_PI_2;

const START: Vec3 = Vec3::new(60.0, 0.0, 60.0);
/// The row facing the camera, and the row turned to show its side, far enough over not to be in the other's pictures.
const SIDE_ROW: Vec3 = Vec3::new(8.0, 0.0, 0.0);
const COLORS: [(&str, Vec3); 3] = [("white", Vec3::new(0.8, 0.8, 0.76)), ("red", Vec3::new(0.55, 0.06, 0.07)), ("navy", Vec3::new(0.05, 0.09, 0.3))];
/// How long the cloth is given to hang still after it's put on, s.
const SETTLE: f32 = 1.5;
const GREY: Vec3 = Vec3::new(0.35, 0.35, 0.37);
const BROWN: Vec3 = Vec3::new(0.3, 0.2, 0.12);

struct Shot {
    name: String,
    /// What each of the three people in the row wears, put on in order.
    wear: [Vec<Garment>; 3],
    side: bool,
    /// Where the camera is and what it looks at, from the middle person's feet, for someone 1.75 m tall; and its field of view.
    eye: Vec3,
    look: Vec3,
    fov: f32,
}

pub struct Clothes {
    dir: PathBuf,
    shots: Vec<Shot>,
    looks: Vec<(&'static str, Build, f32, Vec<Garment>)>,
    people: [[usize; 3]; 2],
    started: bool,
    build: Build,
    spec: String,
    shot: usize,
    beat: usize,
    until: f32,
}

fn at(side: bool, i: usize) -> Vec3 {
    START + Vec3::X * 1.1 * i as f32 + if side { SIDE_ROW } else { Vec3::ZERO }
}

/// "f4" is a woman of fat step 4, "m4:3" a man of fat step 4 and muscle step 3; muscle is the middle one if left out.
fn build_of(spec: &str) -> Option<Build> {
    let (sex, rest) = match spec.split_at_checked(1)? {
        ("f", rest) => (Sex::Female, rest),
        ("m", rest) => (Sex::Male, rest),
        _ => return None,
    };
    let (fat, muscle) = rest.split_once(':').unwrap_or((rest, "1"));
    Some(Build { sex, genitals: true, fat: fat.parse().ok()?, muscle: muscle.parse().ok()? })
}

/// Everyone `looks` pictures: what to call them, who they are and what they've got on.
fn looks() -> Vec<(&'static str, Build, f32, Vec<Garment>)> {
    let on = |layers: &[(Cut, u32, Fit)]| layers.iter().map(|&(cut, color, fit)| Garment::new(cut, dye(color), fit)).collect::<Vec<_>>();
    use {Cut::*, Fit::*};
    let (heavy_man, heavy_woman) = (Build { fat: 3, muscle: 1, ..Build::FIT_MAN }, Build { fat: 3, ..Build::WOMAN });
    vec![
        ("hoodie", Build::FIT_MAN, 1.78, on(&[(Trainers, 0xd8d6d0, Close), (Jeans, 0x2b3a5c, Fitted), (Hoodie, 0x6a6c70, Fitted)])),
        ("coat", Build::FIT_MAN, 1.8, on(&[(Boots, 0x4a3020, Close), (Jeans, 0x22304e, Fitted), (TShirt, 0xc8c8c4, Close), (Coat, 0x20242c, Fitted)])),
        ("shirt", Build::FIT_MAN, 1.74, on(&[(Shoes, 0x3a2618, Close), (Trousers, 0x6e6a5e, Fitted), (Shirt, 0x9db4cf, Fitted)])),
        ("jumper", Build::WOMAN, 1.65, on(&[(Trainers, 0xe0ddd6, Close), (Jeans, 0x4a6488, Close), (Jumper, 0x8c3b34, Fitted)])),
        ("puffer", Build::WOMAN, 1.62, on(&[(Boots, 0x17171a, Close), (Leggings, 0x17171a, Close), (TShirt, 0x9a5a6a, Close), (Coat, 0x5b2230, Fitted)])),
        ("overcoat", Build::WOMAN, 1.66, on(&[(Boots, 0x3a2618, Close), (Jeans, 0x1b1c22, Close), (Jumper, 0xcfc8b8, Fitted), (Overcoat, 0x8a7350, Fitted)])),
        ("guard", Build::FIT_MAN, 1.82, on(&[(Shoes, 0x101012, Close), (Trousers, 0x16161a, Fitted), (Polo, 0x16161a, Fitted), (Vest, 0xb9c414, Fitted)])),
        ("cafe", Build::WOMAN, 1.67, on(&[(Trainers, 0x15151a, Close), (Trousers, 0x16161a, Fitted), (Polo, 0x16161a, Fitted), (Apron, 0x26302a, Fitted)])),
        ("dress", Build::WOMAN, 1.68, on(&[(Bra, 0xe8e8e4, Close), (Shoes, 0x17171a, Close), (Dress, 0x2f4436, Fitted)])),
        ("staff", Build::WOMAN, 1.64, on(&[(Shoes, 0x15151a, Close), (Trousers, 0x1b1c22, Fitted), (Uniform, 0x0a3fa8, Fitted)])),
        ("police", Build::FIT_MAN, 1.85, on(&[(Boots, 0x101012, Close), (Trousers, 0x121318, Fitted), (Polo, 0x121318, Fitted), (Vest, 0x101114, Fitted)])),
        ("heavy", heavy_man, 1.75, on(&[(Trainers, 0x2a2a30, Close), (Jeans, 0x35373d, Fitted), (Polo, 0x2f4436, Loose)])),
        ("fleece", heavy_woman, 1.6, on(&[(Trainers, 0x3a3a40, Close), (Leggings, 0x1b1c22, Close), (Fleece, 0x274b5e, Fitted)])),
    ]
}

fn dye(hex: u32) -> Vec3 {
    let part = |shift: u32| (((hex >> shift) & 255) as f32 / 255.0).powf(2.2);
    Vec3::new(part(16), part(8), part(0))
}

/// Where each of them's looked at from: the camera and what it looks at, for someone 1.75 m tall stood at the origin facing +Z,
/// and its field of view.
const LOOKED_AT: [(&str, Vec3, Vec3, f32); 10] = [
    ("front", Vec3::new(0.45, 1.15, 2.6), Vec3::new(0.0, 0.88, 0.0), 0.72),
    ("back", Vec3::new(-0.7, 1.3, -2.5), Vec3::new(0.0, 0.88, 0.0), 0.72),
    ("side", Vec3::new(2.6, 1.15, 0.3), Vec3::new(0.0, 0.88, 0.0), 0.72),
    ("collar", Vec3::new(0.22, 1.5, 0.62), Vec3::new(0.03, 1.36, 0.0), 0.6),
    ("nape", Vec3::new(0.35, 1.68, -0.62), Vec3::new(0.0, 1.34, -0.05), 0.65),
    ("chest", Vec3::new(0.1, 1.25, 0.85), Vec3::new(0.0, 1.15, 0.0), 0.62),
    ("cuff", Vec3::new(0.62, 1.05, 0.42), Vec3::new(0.2, 0.98, 0.0), 0.6),
    ("waist", Vec3::new(0.15, 1.0, 0.8), Vec3::new(0.03, 0.9, 0.0), 0.6),
    ("knee", Vec3::new(0.5, 0.65, -0.8), Vec3::new(0.05, 0.5, 0.0), 0.7),
    ("shoe", Vec3::new(0.45, 0.42, 0.62), Vec3::new(0.05, 0.07, 0.05), 0.6),
];

impl Clothes {
    /// `build` is a spec such as "f4" or "m4:3", read where `args` come from; what's left is the name part.
    pub fn new(dir: PathBuf, mut args: impl Iterator<Item = String>) -> Clothes {
        let mut only = args.next().unwrap_or_default();
        if only == "looks" {
            let only = args.next().unwrap_or_default();
            let looks = looks().into_iter().filter(|look| look.0.contains(&only)).collect();
            return Clothes { dir, shots: Vec::new(), looks, people: [[0; 3]; 2], started: false, build: Build::MAN, spec: String::new(), shot: 0, beat: 0, until: 0.0 };
        }
        let (mut build, mut spec) = (Build { genitals: true, ..Build::MAN }, "m1".to_string());
        if let Some(asked) = build_of(&only) {
            (build, spec) = (asked, std::mem::take(&mut only));
            only = args.next().unwrap_or_default();
        }
        let mut shots = Vec::new();
        let all = |wear: &dyn Fn(Fit) -> Vec<Garment>, name: String, side: bool| Shot {
            name,
            wear: [wear(Fit::Close), wear(Fit::Fitted), wear(Fit::Loose)],
            side,
            eye: Vec3::new(0.0, 1.0, 3.2),
            look: Vec3::new(0.0, 0.9, 0.0),
            fov: 0.9,
        };
        // each cut alone, at each fit across the row, in each color, from the front and from the side
        for cut in Cut::ALL {
            for (color, rgb) in COLORS {
                for side in [false, true] {
                    shots.push(all(&|fit| vec![Garment::new(cut, rgb, fit)], format!("{}_{color}_{}", cut.name(), if side { "side" } else { "front" }), side));
                }
            }
        }
        // the edges that give: the armpit from the front and the back, the collar and the hem, on the fitted one
        let close = |cut: Cut, what: &str, side: bool, eye: Vec3, look: Vec3| {
            let wear = vec![Garment::new(cut, COLORS[1].1, Fit::Fitted)];
            Shot { name: format!("{}_{what}", cut.name()), wear: [wear.clone(), wear.clone(), wear], side, eye, look, fov: 0.5 }
        };
        for cut in [Cut::Shirt, Cut::Jack, Cut::TShirt, Cut::Blouse, Cut::Dress, Cut::Bra] {
            shots.push(close(cut, "armpit_front", false, Vec3::new(0.5, 1.3, 0.55), Vec3::new(0.17, 1.3, 0.0)));
            shots.push(close(cut, "armpit_back", false, Vec3::new(0.5, 1.3, -0.55), Vec3::new(0.17, 1.3, 0.0)));
            shots.push(close(cut, "collar", false, Vec3::new(0.25, 1.72, 0.5), Vec3::new(0.06, 1.44, 0.0)));
        }
        // the chest and the hips, front and side, where the body's shape decides how cloth lies
        for cut in [Cut::Bra, Cut::TShirt, Cut::Blouse, Cut::Dress] {
            shots.push(close(cut, "bust_front", false, Vec3::new(0.0, 1.3, 0.9), Vec3::new(0.0, 1.3, 0.0)));
            shots.push(close(cut, "bust_side", true, Vec3::new(0.0, 1.3, 0.9), Vec3::new(0.0, 1.3, 0.0)));
        }
        for cut in [Cut::Briefs, Cut::Boxers, Cut::Knickers, Cut::Skirt, Cut::Dress] {
            shots.push(close(cut, "hips_front", false, Vec3::new(0.0, 0.95, 1.0), Vec3::new(0.0, 0.95, 0.0)));
            shots.push(close(cut, "hips_side", true, Vec3::new(0.0, 0.95, 1.0), Vec3::new(0.0, 0.95, 0.0)));
        }
        // the height of each hem, for the camera to look at
        for (cut, hem) in [(Cut::Shirt, 0.84), (Cut::Jack, 0.74), (Cut::TShirt, 0.885), (Cut::Blouse, 0.93), (Cut::Skirt, 0.555), (Cut::Dress, 0.555), (Cut::Boxers, 0.74), (Cut::Trousers, 0.1), (Cut::Briefs, 0.9), (Cut::Knickers, 0.9), (Cut::Socks, 0.14)] {
            shots.push(close(cut, "hem", false, Vec3::new(0.5, hem, 0.8), Vec3::new(0.0, hem, 0.0)));
        }
        // outfits, each layer put on over the last
        let on = |layers: &[(Cut, Vec3, Fit)]| layers.iter().map(|&(cut, color, fit)| Garment::new(cut, color, fit)).collect::<Vec<_>>();
        let (white, red, navy) = (COLORS[0].1, COLORS[1].1, COLORS[2].1);
        let man = on(&[(Cut::Briefs, white, Fit::Close), (Cut::Socks, white, Fit::Close), (Cut::TShirt, white, Fit::Close), (Cut::Trousers, GREY, Fit::Fitted), (Cut::Shirt, navy, Fit::Fitted), (Cut::Jack, red, Fit::Loose), (Cut::Shoes, BROWN, Fit::Close)]);
        let blouse = on(&[(Cut::Knickers, white, Fit::Close), (Cut::Bra, white, Fit::Close), (Cut::Socks, white, Fit::Close), (Cut::Skirt, red, Fit::Fitted), (Cut::Blouse, navy, Fit::Fitted), (Cut::Shoes, BROWN, Fit::Close)]);
        let dress = on(&[(Cut::Knickers, white, Fit::Close), (Cut::Bra, white, Fit::Close), (Cut::Socks, white, Fit::Close), (Cut::Dress, red, Fit::Loose), (Cut::Shoes, BROWN, Fit::Close)]);
        for side in [false, true] {
            let shot = all(&|_| Vec::new(), format!("outfit_{}", if side { "side" } else { "front" }), side);
            shots.push(Shot { wear: [man.clone(), blouse.clone(), dress.clone()], ..shot });
        }
        shots.retain(|shot| shot.name.contains(&only));
        Clothes { dir, shots, looks: Vec::new(), people: [[0; 3]; 2], started: false, build, spec, shot: 0, beat: 1, until: 0.0 }
    }

    /// ANSUR II's mean stature for men and for women (RESEARCH.md, Builds).
    fn height(&self) -> f32 {
        if self.build.sex == Sex::Male { 1.756 } else { 1.629 }
    }

    fn picture_looks(&mut self, ctx: &mut Context) -> bool {
        let at = |k: usize| START + Vec3::X * 3.0 * k as f32;
        if !self.started {
            self.started = true;
            // in front of them and to a side, where it shows how cloth lies
            ctx.sun.direction = Vec3::new(-0.55, 0.62, 0.62).normalize();
            for (k, (_, build, height, wear)) in self.looks.iter().enumerate() {
                let person = spawn_built(ctx, at(k), 0.0, *height, build.mass(*height), *build);
                dress(ctx, person, wear);
            }
        }
        if ctx.time < 2.0 {
            return true;
        }
        let Some((name, _, height, _)) = self.looks.get(self.shot / LOOKED_AT.len()) else { return false };
        let (view, eye, look, fov) = LOOKED_AT[self.shot % LOOKED_AT.len()];
        let (middle, k) = (at(self.shot / LOOKED_AT.len()), height / 1.75);
        ctx.camera.fov_y = fov;
        crate::look_at(ctx, middle + eye * k, middle + look * k);
        self.beat += 1;
        if self.beat == 5 {
            ctx.renderer.screenshot(self.dir.join(format!("look_{name}_{view}.bmp")));
            self.shot += 1;
            self.beat = 0;
        }
        true
    }

    pub fn update(&mut self, ctx: &mut Context) -> bool {
        if !self.looks.is_empty() {
            return self.picture_looks(ctx);
        }
        if !self.started {
            self.started = true;
            for side in [false, true] {
                self.people[side as usize] = std::array::from_fn(|i| spawn_built(ctx, at(side, i), if side { FRAC_PI_2 } else { 0.0 }, self.height(), self.build.mass(self.height()), self.build));
            }
        }
        if ctx.time < 1.6 {
            return true;
        }
        let Some(shot) = self.shots.get(self.shot) else { return false };
        match self.beat {
            1 => {
                for (person, wear) in self.people[shot.side as usize].iter().zip(&shot.wear) {
                    dress(ctx, *person, wear);
                }
                let middle = at(shot.side, 1);
                let k = self.height() / 1.75;
                ctx.camera.fov_y = shot.fov;
                crate::look_at(ctx, middle + shot.eye * k, middle + shot.look * k);
                self.until = ctx.time + SETTLE;
                self.beat = 2;
            }
            2 if ctx.time >= self.until => self.beat = 3,
            2 => {}
            // the picture is a few frames behind what's been set
            6 => {
                ctx.renderer.screenshot(self.dir.join(format!("clothes_{}_{}.bmp", self.spec.replace(':', "m"), shot.name)));
                self.shot += 1;
                self.beat = 1;
            }
            _ => self.beat += 1,
        }
        true
    }
}

/// The shop's people stood in the shop, to be looked at (see the top).
pub struct InShop {
    dir: PathBuf,
    frame: usize,
    row: Vec<PuppetId>,
}

/// Where the middle of the row of them is, on the open floor inside the doors, and how far apart they stand, m.
const ROW: Vec3 = Vec3::new(30.0, 0.0, -14.0);
const APART: f32 = 0.85;

impl InShop {
    pub fn new(dir: PathBuf) -> InShop {
        InShop { dir, frame: 0, row: Vec::new() }
    }
}

impl Game for InShop {
    fn hidden(&self) -> bool {
        std::env::var_os("GLENGINE_SHOW").is_none()
    }

    fn start(&mut self, ctx: &mut Context) {
        ctx.repeat(1, 1);
        crate::shop::build(ctx);
        let people = crate::shop::a_few();
        let middle = (people.len() / 2) as f32 / 2.0 - 0.25;
        for (k, person) in people.into_iter().enumerate() {
            // the second row looks through the gaps in the first
            let at = ROW + Vec3::new(-1.1 * (k % 2) as f32, 0.0, APART * ((k / 2) as f32 + 0.5 * (k % 2) as f32 - middle));
            self.row.push(ctx.spawn_puppet(person, at, FRAC_PI_2));
        }
    }

    fn update(&mut self, ctx: &mut Context, _: f32) {
        const EACH: usize = 12;
        let near = |z: f32| (ROW + Vec3::new(1.05, 1.45, z), ROW + Vec3::new(0.0, 1.15, z));
        let views = [
            ("1m_a", near(-3.0)),
            ("1m_b", near(-1.3)),
            ("1m_c", near(0.4)),
            ("1m_d", near(2.1)),
            ("1m_e", near(3.6)),
            ("3m_a", (ROW + Vec3::new(3.2, 1.6, -1.8), ROW + Vec3::new(0.0, 0.95, -1.8))),
            ("3m_b", (ROW + Vec3::new(3.2, 1.6, 1.8), ROW + Vec3::new(0.0, 0.95, 1.8))),
            ("6m", (ROW + Vec3::new(6.0, 1.65, 0.0), ROW + Vec3::Y * 0.95)),
            ("10m", (ROW + Vec3::new(2.5, 1.65, -9.7), ROW + Vec3::Y * 0.95)),
            ("behind", (ROW + Vec3::new(-4.4, 1.6, 0.5), ROW + Vec3::new(-1.0, 0.95, 0.5))),
        ];
        let settled = self.frame.saturating_sub(90);
        self.frame += 1;
        if let Some((name, (eye, look))) = views.get(settled / EACH) {
            crate::look_at(ctx, *eye, *look);
            ctx.camera.fov_y = 1.1;
            if self.frame > 90 && settled % EACH == EACH - 1 {
                ctx.renderer.screenshot(self.dir.join(format!("shop_{name}.bmp")));
            }
            return;
        }
        // off they go, past the camera
        let walked = settled - views.len() * EACH;
        for (k, &id) in self.row.iter().enumerate() {
            if let Some(puppet) = ctx.puppet_mut(id) {
                puppet.walk = Vec3::X * (1.1 + 0.05 * (k % 5) as f32);
            }
        }
        crate::look_at(ctx, ROW + Vec3::new(4.5, 1.5, -3.6), ROW + Vec3::new(1.2, 1.0, 0.5));
        if [30, 42, 54, 66].contains(&walked) {
            ctx.renderer.screenshot(self.dir.join(format!("shop_walk_{walked}.bmp")));
        }
        if walked > 70 {
            ctx.quit();
        }
    }
}
