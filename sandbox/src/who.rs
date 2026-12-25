//! Who the Tab panel's "person" puts down: a page of the panel to choose their body and what they wear, each garment in
//! a colour and a fit, then to put them down ahead or to become them.

use glengine::glam::{Vec2, Vec3, Vec4};
use glengine::*;

/// What a garment can be dyed, and what to call it.
const DYES: [(&str, Vec3); 11] = [
    ("white", Vec3::new(0.85, 0.85, 0.82)),
    ("black", Vec3::new(0.035, 0.035, 0.04)),
    ("navy", Vec3::new(0.05, 0.07, 0.18)),
    ("red", Vec3::new(0.5, 0.06, 0.05)),
    ("green", Vec3::new(0.12, 0.28, 0.12)),
    ("grey", Vec3::new(0.32, 0.32, 0.33)),
    ("beige", Vec3::new(0.66, 0.58, 0.44)),
    ("brown", Vec3::new(0.25, 0.14, 0.07)),
    ("pink", Vec3::new(0.78, 0.45, 0.5)),
    ("yellow", Vec3::new(0.75, 0.6, 0.15)),
    ("sky blue", Vec3::new(0.35, 0.5, 0.72)),
];

/// The garments in the order they go on, underwear first, which is the order they're cut round each other in.
const ORDER: [Cut; 27] = [
    Cut::Briefs, Cut::Boxers, Cut::Knickers, Cut::Bra, Cut::Socks, Cut::Shoes, Cut::Trainers, Cut::Boots, Cut::Hose, Cut::Leggings, Cut::Jeans, Cut::Trousers, Cut::Skirt,
    Cut::TShirt, Cut::Shirt, Cut::Blouse, Cut::Polo, Cut::Uniform, Cut::Dress, Cut::Jumper, Cut::Hoodie, Cut::Fleece, Cut::Jack, Cut::Coat, Cut::Overcoat, Cut::Vest, Cut::Apron,
];

/// The steps of `Build::fat` and `Build::muscle` by name.
const FAT: [&str; 5] = ["lean", "average", "overweight", "obese", "very obese"];
const MUSCLE: [&str; 4] = ["slight", "average", "fit", "bodybuilder"];

const LINE: f32 = 19.0;
const TEXT: f32 = 12.0;
const COLUMN: f32 = 300.0;
const CORNER: Vec2 = Vec2::new(18.0, 16.0);
const HEADING: Vec4 = Vec4::new(0.95, 0.72, 0.35, 1.0);
const WRITING: Vec4 = Vec4::new(0.86, 0.87, 0.88, 1.0);
const DIM: Vec4 = Vec4::new(0.5, 0.52, 0.55, 1.0);

/// One garment on the list.
#[derive(Clone, Copy, PartialEq)]
struct Wearing {
    cut: Cut,
    on: bool,
    dye: usize,
    fit: Fit,
}

/// Who's chosen.
pub struct Who {
    pub build: Build,
    pub height: f32,
    wearing: Vec<Wearing>,
}

/// What the page was asked to do.
pub enum Asked {
    Spawn,
    Become,
    Back,
}

impl Default for Who {
    fn default() -> Who {
        Who::dressed(Sex::Male)
    }
}

impl Who {
    /// Someone of `sex` at ANSUR II's mean stature, as they are until chosen otherwise, in everyday clothes.
    fn dressed(sex: Sex) -> Who {
        let build = if sex == Sex::Male { Build::FIT_MAN } else { Build::WOMAN };
        let height = if sex == Sex::Male { 1.756 } else { 1.629 };
        let worn: &[(Cut, usize)] = match sex {
            Sex::Male => &[(Cut::Briefs, 0), (Cut::Socks, 1), (Cut::TShirt, 0), (Cut::Trousers, 2), (Cut::Shirt, 10), (Cut::Shoes, 7)],
            Sex::Female => &[(Cut::Knickers, 0), (Cut::Bra, 0), (Cut::Socks, 1), (Cut::Blouse, 0), (Cut::Skirt, 2), (Cut::Shoes, 1)],
        };
        let wearing = ORDER
            .iter()
            .map(|&cut| {
                let worn = worn.iter().find(|w| w.0 == cut);
                Wearing { cut, on: worn.is_some(), dye: worn.map_or(0, |w| w.1), fit: Fit::Fitted }
            })
            .collect();
        Who { build, height, wearing }
    }

    /// What they're wearing, in the order it goes on.
    pub fn garments(&self) -> Vec<Garment> {
        self.wearing.iter().filter(|w| w.on).map(|w| Garment::new(w.cut, DYES[w.dye].1, w.fit)).collect()
    }

    pub fn mass(&self) -> f32 {
        self.build.mass(self.height)
    }

    /// Puts them down three meters ahead, facing back.
    pub fn put_down(&self, ctx: &mut Context) {
        let ahead = ctx.camera.position + ctx.camera.forward().with_y(0.0).normalize_or(Vec3::NEG_Z) * 3.0;
        let ground = ctx.world.raycast(ahead + Vec3::Y * 0.5, Vec3::NEG_Y, 50.0).map_or(ahead.with_y(0.0), |hit| hit.point);
        let person = spawn_built(ctx, ground, ctx.camera.yaw, self.height, self.mass(), self.build);
        dress(ctx, person, &self.garments());
    }

    /// A body like theirs for the player, where the player stands.
    pub fn become_them(&self, ctx: &mut Context) -> Player {
        let at = ctx.camera.position + ctx.camera.forward().with_y(0.0) * 0.5;
        let ground = ctx.world.raycast(at, Vec3::NEG_Y, 100.0).map_or(at.with_y(0.0), |hit| hit.point);
        let new = Player::spawn_as(ctx, ground, ctx.camera.yaw, self.height, self.mass(), self.build);
        dress(ctx, new.human, &self.garments());
        new.train(ctx);
        new
    }

    /// Draws the page and changes whatever's clicked: a left click takes a setting on and a right click back.
    pub fn draw(&mut self, ctx: &mut Context) -> Option<Asked> {
        let cursor = ctx.input.cursor;
        let [left, right] = [MouseButton::Left, MouseButton::Right].map(|b| ctx.input.mouse_pressed(b));
        let size = Vec2::new(COLUMN * 3.0 + 12.0, LINE * (ORDER.len() as f32 + 3.6));
        ctx.ui.rect(CORNER, size, Vec4::new(0.03, 0.035, 0.04, 0.88));
        // a place on the page that's lit under the cursor, and which way it was clicked: 1 on, -1 back
        let clicked = |ctx: &mut Context, at: Vec2, width: f32| -> i32 {
            let over = (cursor - at + Vec2::new(4.0, 4.0)).cmpge(Vec2::ZERO).all() && (cursor - at).cmplt(Vec2::new(width, LINE - 4.0)).all();
            if !over {
                return 0;
            }
            ctx.ui.rect(at - Vec2::new(4.0, 4.0), Vec2::new(width, LINE), Vec4::new(0.3, 0.34, 0.4, 0.8));
            left as i32 - right as i32
        };
        let step = |at: usize, by: i32, count: usize| (at as i32 + by).rem_euclid(count as i32) as usize;
        let column = |i: usize| CORNER + Vec2::new(12.0 + COLUMN * i as f32, 10.0);
        let row = |i: usize, k: usize| column(i) + Vec2::new(0.0, LINE * (k as f32 + 1.2));
        let mut asked = None;

        let before = (self.build, self.wearing.clone());
        ctx.ui.text(column(0), TEXT, HEADING, "BODY");
        let b = &self.build;
        let rows = [
            if b.sex == Sex::Male { "a man" } else { "a woman" }.into(),
            format!("{:.2} m tall", self.height),
            format!("fat: {}", FAT[b.fat as usize]),
            format!("muscle: {}", MUSCLE[b.muscle as usize]),
            format!("genitals: {}", if b.genitals { "yes" } else { "no, smooth" }),
            "dress as usual".into(),
            "nothing on".into(),
        ];
        for (k, text) in rows.iter().enumerate() {
            let by = clicked(ctx, row(0, k), COLUMN - 12.0);
            ctx.ui.text(row(0, k), TEXT, WRITING, text);
            if by == 0 {
                continue;
            }
            let b = &mut self.build;
            match k {
                0 => {
                    let sex = if b.sex == Sex::Male { Sex::Female } else { Sex::Male };
                    let kept = *b;
                    *self = Who::dressed(sex);
                    (self.build.fat, self.build.muscle, self.build.genitals) = (kept.fat, kept.muscle, kept.genitals);
                }
                // a centimeter a click, between the shortest and tallest few in a thousand adults
                1 => self.height = (self.height + 0.01 * by as f32).clamp(1.45, 2.05),
                2 => b.fat = step(b.fat as usize, by, FAT.len()) as u8,
                3 => b.muscle = step(b.muscle as usize, by, MUSCLE.len()) as u8,
                4 => b.genitals = !b.genitals,
                5 => self.wearing = Who::dressed(b.sex).wearing,
                _ => self.wearing.iter_mut().for_each(|w| w.on = false),
            }
        }
        ctx.ui.text(row(0, rows.len() + 1), TEXT, DIM, &format!("weighs {:.0} kg", self.mass()));

        ctx.ui.text(column(1), TEXT, HEADING, "WEARING");
        for (k, w) in self.wearing.iter_mut().enumerate() {
            let at = row(1, k);
            if clicked(ctx, at, 110.0) != 0 {
                w.on = !w.on;
            }
            let by = clicked(ctx, at + Vec2::X * 115.0, 80.0);
            w.dye = step(w.dye, by, DYES.len());
            // underwear, hose, socks and shoes are only made close
            let fits = Garment::new(w.cut, Vec3::ONE, Fit::Loose).fit == Fit::Loose;
            if fits {
                let by = clicked(ctx, at + Vec2::X * 200.0, 85.0);
                w.fit = Fit::ALL[step(Fit::ALL.iter().position(|&f| f == w.fit).unwrap_or(1), by, Fit::ALL.len())];
            }
            let shade = if w.on { WRITING } else { DIM };
            ctx.ui.text(at, TEXT, shade, &format!("{} {}", if w.on { "+" } else { "-" }, w.cut.name()));
            ctx.ui.rect(at + Vec2::new(115.0, 1.0), Vec2::splat(TEXT), DYES[w.dye].1.extend(1.0));
            ctx.ui.text(at + Vec2::X * 132.0, TEXT, shade, DYES[w.dye].0);
            if fits {
                ctx.ui.text(at + Vec2::X * 200.0, TEXT, shade, &format!("{:?}", w.fit).to_lowercase());
            }
        }

        ctx.ui.text(column(2), TEXT, HEADING, "THEN");
        for (k, (text, then)) in [("put them down ahead", Asked::Spawn), ("become them", Asked::Become), ("back", Asked::Back)].into_iter().enumerate() {
            if clicked(ctx, row(2, k), COLUMN - 12.0) != 0 {
                asked = Some(then);
            }
            ctx.ui.text(row(2, k), TEXT, WRITING, text);
        }
        let foot = CORNER + Vec2::new(12.0, size.y - LINE);
        ctx.ui.text(foot, 10.0, Vec4::new(0.6, 0.62, 0.65, 1.0), "left click: a garment on or off, the next colour or fit    right click: back    Tab: close");
        // whoever's chosen now is made ready while the page is still open
        if (self.build, &self.wearing) != (before.0, &before.1) {
            prepare(self.build, &self.garments());
        }
        asked
    }
}

/// `--who <dir>`: the page as it's drawn, and a man and a woman put down from it, to look at without playing.
pub struct Pictures {
    pub dir: std::path::PathBuf,
    pub frame: usize,
    who: Who,
}

impl Pictures {
    pub fn new(dir: std::path::PathBuf) -> Pictures {
        Pictures { dir, frame: 0, who: Who::default() }
    }

    pub fn update(&mut self, ctx: &mut Context) -> bool {
        if self.frame == 0 {
            crate::look_at(ctx, Vec3::new(60.0, 1.6, 64.0), Vec3::new(60.0, 1.0, 60.0));
            self.who.put_down(ctx);
            self.who = Who::dressed(Sex::Female);
            crate::look_at(ctx, Vec3::new(61.2, 1.6, 64.0), Vec3::new(61.2, 1.0, 60.0));
            self.who.put_down(ctx);
        }
        self.frame += 1;
        if ctx.time < 1.6 {
            return true;
        }
        crate::look_at(ctx, Vec3::new(60.6, 1.3, 63.2), Vec3::new(60.6, 1.0, 61.0));
        match self.frame {
            f if f < 200 => {
                self.who.draw(ctx);
                if f == 199 {
                    ctx.renderer.screenshot(self.dir.join("who_page.bmp"));
                }
            }
            203 => ctx.renderer.screenshot(self.dir.join("who_people.bmp")),
            f if f > 205 => return false,
            _ => {}
        }
        true
    }
}
