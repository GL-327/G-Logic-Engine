//! What makes someone someone: their coloring, their hair, ears, and eyes that look about, blink, and stay
//! open when they're dead. Drawn with the skin, from a few bones of their own beside the body's pieces.

use crate::build::{Build, Sex};
use crate::cloth::Fabric;
use crate::flesh::Template;
use crate::hair::{self, Hat, Style};
use crate::likeness::Likeness;
use crate::meshing::noise;
use glam::{Mat4, Quat, Vec2, Vec3};
use glengine_physics::Rng;
use glengine_render::{Material, MeshData, Surface};
use std::ops::Range;

/// Bones after the body's pieces: the left and right eyeball, then their upper lids.
pub(crate) const BONES: usize = 4;
/// The middle of the left eye, and an eyeball's and a lid's radius, template frame.
pub(crate) const EYE: Vec3 = Vec3::new(0.032, 1.64, 0.0695);
pub(crate) const EYES: [Vec3; 2] = [EYE, Vec3::new(-EYE.x, EYE.y, EYE.z)];
pub(crate) const EYEBALL: f32 = 0.0119;
const LID: f32 = 0.013;
/// Half the width and height of the opening in the skin the lids fill.
pub(crate) const OPENING: (f32, f32) = (0.0134, 0.0056);
/// Where the edges of open lids are, rad up round the eye: the upper one covers the top of the iris, 3.7 mm over the
/// middle of the pupil, and the lower one just meets the bottom of it.
const LIDS: (f32, f32) = (0.29, -0.4);
/// How far a lid turns from open to shut, rad.
const SHUTS: f32 = LIDS.0 - LIDS.1;
const DEAD_LID: f32 = 0.45;

/// Someone's coloring.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Looks {
    pub(crate) skin: Vec3,
    pub(crate) hair: Vec3,
    pub(crate) style: Style,
    /// How long it's grown on top, m.
    pub(crate) length: f32,
    pub(crate) beard: bool,
    /// What's on their head, and what color it is.
    pub(crate) hat: Option<(Hat, Vec3)>,
    pub(crate) glasses: bool,
    iris: Vec3,
    pub(crate) likeness: Likeness,
    pub(crate) seed: u32,
}

impl Looks {
    pub(crate) fn new(seed: u64) -> Looks {
        let mut rng = Rng::new(seed);
        // melanin decides skin and hair together, though never exactly
        let melanin = rng.f32().powi(2);
        let skin = Vec3::new(0.8, 0.585, 0.48).lerp(Vec3::new(0.2, 0.105, 0.065), melanin) * rng.range(0.94, 1.05);
        let dark = (melanin * 2.5 + rng.f32() * 0.9).min(1.0);
        let fair = if rng.f32() < 0.12 { Vec3::new(0.33, 0.1, 0.03) } else { Vec3::new(0.42, 0.29, 0.15) };
        let hair = fair.lerp(Vec3::new(0.02, 0.014, 0.011), dark);
        let irises = [Vec3::new(0.14, 0.2, 0.26), Vec3::new(0.15, 0.2, 0.13), Vec3::new(0.2, 0.11, 0.045), Vec3::new(0.09, 0.045, 0.02)];
        let iris = irises[((melanin * 3.0 + rng.range(0.0, 2.4)) as usize).min(3)];
        let length = if rng.f32() < 0.12 { Style::Clipped.long() } else { rng.range(0.008, 0.045) };
        let style = if length < 0.015 { Style::Clipped } else if length < 0.032 { Style::Short } else { Style::Swept };
        Looks { skin, hair, style, length, beard: false, hat: None, glasses: false, iris, likeness: Likeness::new(&mut rng), seed: seed as u32 }
    }

    /// Whoever `seed` makes of someone of `build` at `age`.
    pub(crate) fn of(build: &Build, age: f32, seed: u64) -> Looks {
        let looks = Looks::new(seed);
        let man = build.sex == Sex::Male;
        if man { looks } else { looks.as_woman() }.aged(age, man)
    }

    /// Nobody in particular, with skin and hair of plain white for whoever's figure it is to be tinted (see `figure`).
    pub(crate) fn plain(style: Style) -> Looks {
        Looks { skin: Vec3::ONE, hair: Vec3::ONE, style, length: style.long(), beard: false, hat: None, glasses: false, iris: Vec3::new(0.12, 0.09, 0.06), likeness: Likeness::plain(), seed: 5 }
    }

    /// Something of theirs between nought and 1 that's nothing to do with the rest of it, the `which`th there is. Seeds are often big:
    /// what's left over from one times a fraction was nought for all of those, and every man in the shop past 25 was bald for it.
    pub(crate) fn own(&self, which: u64) -> f32 {
        Rng::new((self.seed as u64) << 8 | which).f32()
    }

    /// The same person at `age`, years. Hair goes grey over a couple of decades that start in the thirties for most, unless it's
    /// dyed, and men's goes back from the brow; some have lost it, or shave it off, and some have beards. The lines of a face
    /// deepen. How many and how fast are estimates.
    pub(crate) fn aged(mut self, age: f32, man: bool) -> Looks {
        let grey = ((age - 34.0 - 14.0 * self.own(1)) / 24.0).clamp(0.0, 1.0);
        let dyed = !man && self.own(2) < 0.5;
        self.hair = self.hair.lerp(Vec3::new(0.6, 0.59, 0.56), if dyed { 0.12 * grey } else { grey });
        if man && age > 25.0 {
            let (lost, back) = (0.025 + 0.0016 * (age - 25.0), 0.009 * (age - 27.0));
            let shorn = |looks: Looks, style: Style| Looks { style, length: style.long() * (0.85 + 0.3 * looks.own(3)), ..looks };
            self = match self.own(4) {
                roll if roll < lost * 0.5 => shorn(self, Style::Bald),
                roll if roll < lost => shorn(self, Style::Ring),
                roll if roll < lost + back => shorn(self, Style::Receding),
                roll if roll > 0.92 => shorn(self, Style::Shaggy),
                _ => self,
            };
            self.beard = self.own(5) < 0.24;
        }
        self.likeness.deepen(1.0 + ((age - 30.0) / 30.0).clamp(0.0, 1.6));
        self
    }

    /// The same person's hair as a woman wears it: cut short, to her jaw, or tied up behind. Longer and loose would hang through her
    /// shoulders, which hair fixed to the head can't move out of the way of.
    pub(crate) fn as_woman(mut self) -> Looks {
        let roll = self.own(1);
        self.style = match roll {
            roll if roll < 0.15 => Style::Crop,
            roll if roll < 0.5 => Style::Bob,
            roll if roll < 0.6 => Style::Shaggy,
            roll if roll < 0.85 => Style::Tail,
            _ => Style::Bun,
        };
        self.length = if self.style == Style::Bob { 0.08 + 0.07 * roll } else { self.style.long() * (0.88 + 0.24 * self.own(3)) };
        self
    }

    /// How much a point of the head's skin is the color of the hair that grows out of it.
    pub(crate) fn shaded(&self, p: Vec3) -> f32 {
        let beard = if self.beard { 0.8 * hair::beard_cover(p) } else { 0.0 };
        (0.94 * hair::hair_cover(p, self.style)).max(beard)
    }

    /// With this on their head and their nose.
    pub(crate) fn wearing(mut self, hat: Option<(Hat, Vec3)>, glasses: bool) -> Looks {
        (self.hat, self.glasses) = (hat, glasses);
        if hat.is_some() && self.style != self.style.under_a_hat() {
            self.style = self.style.under_a_hat();
            self.length = self.style.long();
        }
        self
    }

    /// The same cloth as it comes to this person: no two dye lots or wardrobes match. Quilting and leather are left alone.
    pub(crate) fn dyed(&self, fabric: Fabric) -> Fabric {
        let dyes = if fabric == Fabric::LINEN {
            [Vec3::new(0.72, 0.68, 0.58), Vec3::new(0.33, 0.4, 0.48), Vec3::new(0.62, 0.48, 0.28), Vec3::new(0.36, 0.43, 0.31), Vec3::new(0.55, 0.3, 0.24)]
        } else if fabric == Fabric::WOOL || fabric == Fabric::WORSTED {
            [fabric.color, Vec3::new(0.07, 0.09, 0.15), Vec3::new(0.15, 0.1, 0.06), Vec3::new(0.09, 0.12, 0.08), Vec3::new(0.11, 0.11, 0.115)]
        } else {
            return fabric;
        };
        let mut rng = Rng::new(self.seed as u64 ^ (fabric.cut * 977.0) as u64);
        let color = dyes[((rng.f32() * 5.0) as usize).min(4)] * rng.range(0.85, 1.12);
        Fabric { color, ..fabric }
    }
}

/// What the eyes are doing.
#[derive(Clone, Debug)]
pub(crate) struct Eyes {
    /// 0 open, 1 shut.
    lid: f32,
    /// How they're turned in the head, and where they're going next.
    gaze: Quat,
    to: Quat,
    blink_in: f32,
    look_in: f32,
    rng: Rng,
}

impl Eyes {
    pub(crate) fn new(seed: u64) -> Eyes {
        Eyes { lid: 0.0, gaze: Quat::IDENTITY, to: Quat::IDENTITY, blink_in: 1.0, look_in: 0.5, rng: Rng::new(seed ^ 0xE4E5) }
    }

    /// People blink every few seconds, for about a seventh of one, and their eyes flick from thing to
    /// thing two or three times a second and hardly move between. `toward` is what they're watching, in
    /// the head's own frame.
    pub(crate) fn step(&mut self, alive: bool, awake: bool, hurting: f32, toward: Option<Vec3>, dt: f32) {
        self.blink_in -= dt;
        self.look_in -= dt;
        if self.look_in < 0.0 && awake {
            self.look_in = self.rng.range(0.25, 1.6);
            let near = toward.and_then(|t| t.try_normalize()).filter(|t| t.z > 0.3).unwrap_or(Vec3::Z);
            let off = near + Vec3::new(self.rng.range(-0.14, 0.14), self.rng.range(-0.07, 0.06), 0.0);
            self.to = Quat::from_rotation_arc(Vec3::Z, off.normalize());
        }
        if self.blink_in < -0.14 {
            self.blink_in = self.rng.range(1.6, 5.5);
        }
        let shut = match (alive, awake) {
            (false, _) => DEAD_LID,
            (true, false) => 1.0,
            _ if self.blink_in < 0.0 => 1.0,
            // screwed up against the pain
            _ => (hurting * 0.45).min(0.6),
        };
        self.lid += (shut - self.lid) * (1.0 - (-dt / 0.02).exp());
        self.gaze = self.gaze.slerp(self.to, 1.0 - (-dt / 0.015).exp());
    }

    /// The bones' turns in the template's frame, in the order of `BONES`.
    pub(crate) fn turns(&self) -> [Mat4; BONES] {
        let about = |x: f32, turn: Quat| {
            let middle = Vec3::new(x, EYE.y, EYE.z);
            Mat4::from_translation(middle) * Mat4::from_quat(turn) * Mat4::from_translation(-middle)
        };
        let lid = Quat::from_rotation_x(self.lid * SHUTS);
        [about(EYE.x, self.gaze), about(-EYE.x, self.gaze), about(EYE.x, lid), about(-EYE.x, lid)]
    }
}

/// How far outside the openings the eyes look out of a point of the skin is; less than 0 inside one.
pub(crate) fn outside_eyes(p: Vec3) -> f32 {
    if p.z < 0.05 || (p.y - EYE.y).abs() > 0.03 {
        return 1.0;
    }
    let out = p.x.abs() - EYE.x;
    // two arches that meet at the corners, the upper one higher and the outer corner a little above the inner
    let (across, up) = ((out + 0.0006) / OPENING.0, (p.y - EYE.y - 0.001 - 0.07 * out) / OPENING.1);
    up.abs() + across * across - 1.0
}

/// The eyeballs and lids, hung from bone `first` on, the lower lids from the `head`. Only as much of them as shows from a
/// few meters, unless it's from `close` to.
pub(crate) fn eyes_mesh(template: &Template, looks: &Looks, head: u32, first: u32, close: bool) -> [MeshData; 2] {
    let even = |rows: usize| (0..=rows).map(|r| r as f32 / rows as f32).collect::<Vec<_>>();
    std::array::from_fn(|k| {
        let side = if k == 0 { 1.0f32 } else { -1.0 };
        let mut mesh = MeshData::default();
        let middle = Vec3::new(EYE.x * side, EYE.y, EYE.z);
        let mut patch = |radius: &dyn Fn(f32) -> f32, rows: &[f32], columns: usize, bone: u32, at: &dyn Fn(f32, f32) -> Vec3, stuff: &dyn Fn(Vec3) -> Material| {
            let base = mesh.vertices.len() as u32;
            for &r in rows {
                for c in 0..=columns {
                    let n = at(r, c as f32 / columns as f32);
                    let p = middle + n * radius(r);
                    mesh.add_skinned_vertex(p, p, n, stuff(n), [bone; 3], [0.0; 2]);
                }
            }
            let wide = columns as u32 + 1;
            for r in 0..rows.len() as u32 - 1 {
                for c in 0..columns as u32 {
                    let i = base + r * wide + c;
                    let at = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
                    let (a, b, d) = (at(i), at(i + 1), at(i + wide + 1));
                    let quad = [i, i + 1, i + wide + 1, i, i + wide + 1, i + wide];
                    // outwards, whichever way the rows run
                    if (b - a).cross(d - a).dot(a - middle) < 0.0 {
                        mesh.indices.extend(quad.iter().rev());
                    } else {
                        mesh.indices.extend(quad);
                    }
                }
            }
        };
        // rings out from the pupil, close together where the iris needs them
        let ball = |r: f32, c: f32| {
            let (off, round) = (1.5 * r * (0.35 + 0.65 * r), c * std::f32::consts::TAU);
            Vec3::new(off.sin() * round.cos(), off.sin() * round.sin(), off.cos())
        };
        // or just where the pupil, the iris and what shows of the white end
        let rings = if close { even(26) } else { vec![0.0, 0.206, 0.233, 0.475, 0.51, 0.78] };
        patch(&|_| EYEBALL, &rings, if close { 36 } else { 10 }, first + k as u32, &ball, &|n| {
            let off = n.z.clamp(-1.0, 1.0).acos() * EYEBALL;
            let round = n.y.atan2(n.x);
            let streak = noise(Vec3::new(round.cos() * 9.0, round.sin() * 9.0, off * 300.0), looks.seed);
            let blend = |from: f32, to: f32| ((off - from) / (to - from)).clamp(0.0, 1.0);
            // the iris is lighter and browner round the pupil and dark at its rim, and runs into the white over half a millimeter
            let iris = looks.iris.lerp(looks.iris * 1.5 + Vec3::new(0.03, 0.02, 0.0), 1.0 - blend(0.002, 0.0038)) * (1.0 + 0.5 * streak) * (1.0 - 0.75 * blend(0.0046, 0.0057));
            // the white is never white: yellowish, with vessels towards the corners
            let white = Vec3::new(0.6, 0.555, 0.5).lerp(Vec3::new(0.56, 0.22, 0.18), ((n.x.abs() - 0.45).max(0.0) * 0.8 + 0.05 * streak.max(0.0)).min(1.0));
            let color = Vec3::splat(0.005).lerp(iris, blend(0.0017, 0.0021)).lerp(white, blend(0.0056, 0.0062));
            // the lids and lashes shade it, the upper one most
            let shade = 1.0 - 0.5 * ((n.y + 0.02) / 0.34).clamp(0.0, 1.0) - 0.25 * ((-n.y - 0.2) / 0.25).clamp(0.0, 1.0) - 0.35 * ((n.x.abs() - 0.5) / 0.4).clamp(0.0, 1.0);
            Material::new(color * shade, 0.1, 0.0, Surface::Plain)
        });
        // a lid is a piece of a slightly bigger ball, from its edge up (or down) and back under the skin
        let lid = |from: f32, to: f32| {
            move |r: f32, c: f32| {
                let across = (c - 0.5) * 2.9;
                // the edge is an arch, meeting the other lid's at the corners, where the eyeball's nearly turned away
                let edge = from * (1.0 - (c * 2.0 - 1.0).powi(4) * 2.6).max(0.0);
                let up = edge + (to - edge) * r;
                Vec3::new(across.sin() * up.cos(), up.sin(), across.cos() * up.cos())
            }
        };
        let skin = Material { color: looks.skin * Vec3::new(0.93, 0.85, 0.83), ..Material::SKIN };
        // pink and wet along the edge, darkened by the roots of the lashes on the upper one
        let wet = Material { color: looks.skin * Vec3::new(0.66, 0.4, 0.36), roughness: 0.35, ..Material::SKIN };
        let dark = Material::new(looks.hair.min(Vec3::splat(0.05)), 0.7, 0.0, Surface::Plain);
        let skinned = |edge: f32| move |n: Vec3| if (n.y.asin() - edge).abs() > 0.04 { skin } else if edge > 0.0 { dark } else { wet };
        // closer in under the skin, so it stays there
        let tucked = |r: f32| LID - 0.0008 * (r * 5.0).min(1.0);
        let (upper, lower, across) = if close { (even(8), even(6), 24) } else { (vec![0.0, 0.15, 1.0], vec![0.0, 0.2, 1.0], 6) };
        patch(&tucked, &upper, across, first + 2 + k as u32, &lid(LIDS.0, 1.75), &skinned(LIDS.0));
        patch(&tucked, &lower, across, head, &lid(LIDS.1, -1.3), &skinned(LIDS.1));
        if !close {
            return mesh;
        }
        // the pink of the corners, most of it in the inner one, just inside the skin there
        let anatomy = &template.quick;
        let at = Vec3::new(EYE.x - 0.012, EYE.y - 0.0006, 0.0);
        let skin_at = (0..80).map(|i| 0.1 - i as f32 * 0.0005).find(|&z| anatomy.depth(at.with_z(z)) > 0.0).unwrap_or(EYE.z);
        let radii = Vec3::new(0.0032, 0.0026, 0.003);
        let mut pink = MeshData::sphere(1.0, 12, 8, wet);
        for v in &mut pink.vertices {
            let n = Vec3::from(v.position);
            v.position = (Vec3::new(at.x * side, at.y, skin_at - radii.z - 0.0022) + n * radii).into();
            v.rest = v.position;
            v.normal = (n / radii).normalize().into();
            v.bones = [head; 3];
        }
        mesh.append(&pink);
        // and behind that the lining of the lids, past the sides of the eyeball
        let base = mesh.vertices.len() as u32;
        // just past the corners of the opening: any further out and it comes through the skin there
        for (x, y) in [(-0.0148, -0.009), (0.0148, -0.009), (0.0148, 0.009), (-0.0148, 0.009)] {
            let p = middle + Vec3::new(x, y, 0.0005);
            mesh.add_skinned_vertex(p, p, Vec3::Z, Material { color: wet.color * 0.7, ..wet }, [head; 3], [0.0; 2]);
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        // lashes: the upper ones longest towards the outside, out and up from the lid's edge and with it when it shuts.
        // They stick together in clumps of two or three, which is what shows of them from a little way off: single
        // ones are under half a millimeter, less than a pixel from a metre, and drew as a ring of loose dots. The
        // lower ones are finer and fairer, and from a little way off hardly show
        let mut rng = Rng::new(looks.seed as u64 ^ 0x1A5);
        let fair = Material { color: dark.color.lerp(looks.skin * 0.45, 0.5), ..dark };
        for (count, edge, long, up, bone, wide, stuff) in [(16, LIDS.0, 0.0075, 0.5, first + 2 + k as u32, 0.0005, dark), (9, LIDS.1, 0.0035, -0.5, head, 0.0003, fair)] {
            for i in 0..count {
                let c = 0.1 + 0.8 * (i as f32 + rng.range(0.0, 0.9)) / count as f32;
                let from = lid(edge, 1.0)(0.0, c);
                let out = side * (c - 0.5);
                let root = middle + from * (LID + 0.0002);
                let lean = (from * Vec3::new(1.0, 0.35, 1.0) + Vec3::X * (0.9 * (c - 0.5) + rng.range(-0.12, 0.12))).normalize();
                let long = long * (0.75 + 0.5 * out) * rng.range(0.75, 1.1);
                let wide = lean.cross(Vec3::Y).normalize_or(Vec3::X) * wide;
                let (half, tip) = (root + lean * long * 0.55 + Vec3::Y * up * long * 0.15, root + lean * long * 0.85 + Vec3::Y * up * long * 0.8);
                let base = mesh.vertices.len() as u32;
                for p in [root - wide, root + wide, half - wide * 0.8, half + wide * 0.8, tip - wide * 0.35, tip + wide * 0.35] {
                    mesh.add_skinned_vertex(p, p, from, stuff, [bone; 3], [0.0; 2]);
                }
                // both sides of each strip
                mesh.indices.extend([0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4, 2, 1, 0, 2, 3, 1, 4, 3, 2, 4, 5, 3].map(|i| base + i));
            }
        }
        // the skin round the eye is moved to make the face this person's (see `Likeness::moves`), and what sits in it
        // goes with it, or the pink of the corners and the lining of the lids stick out through it. The eyeball, its
        // first 27 by 37 points, stays round
        for v in &mut mesh.vertices[27 * 37..] {
            v.position = (Vec3::from(v.position) + looks.likeness.moves(Vec3::from(v.position))).into();
        }
        mesh
    })
}

pub(crate) struct Features {
    pub(crate) eyes: [MeshData; 2],
    scalp: MeshData,
    /// Every tuft of hair, then what's worn, then the two ears.
    roots: Vec<Root>,
    tufts: usize,
}

struct Root {
    at: Vec3,
    cell: Option<(usize, usize)>,
    seg3: Option<usize>,
    vertices: Range<usize>,
    indices: Range<usize>,
}

impl Features {
    pub(crate) fn new(template: &Template, looks: &Looks) -> Features {
        let mut face = Features { eyes: eyes_mesh(template, looks, 0, 1, true), scalp: MeshData::default(), roots: Vec::new(), tufts: 0 };
        for (root, points, normal, stuff) in hair::tufts(template, looks) {
            face.add_at(template, root, |mesh| {
                let base = mesh.vertices.len() as u32;
                for &p in &points {
                    mesh.add_vertex(p + looks.likeness.moves(p), normal, stuff);
                }
                // a strip of pairs across it, to its tip
                let pairs = (points.len() as u32 - 1) / 2;
                for i in 0..pairs - 1 {
                    mesh.indices.extend([2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 1, 2 * i + 3, 2 * i + 2].map(|k| base + k));
                }
                mesh.indices.extend([2 * pairs - 2, 2 * pairs - 1, 2 * pairs].map(|k| base + k));
            });
        }
        face.tufts = face.roots.len();
        if let Some((hat, color)) = looks.hat {
            for (root, corners, normals, stuff) in hair::hat(template, hat, color) {
                face.add_at(template, root, |mesh| {
                    let base = mesh.vertices.len() as u32;
                    for (p, normal) in corners.into_iter().zip(normals) {
                        mesh.add_vertex(p + looks.likeness.moves(p), normal, stuff);
                    }
                    mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
                });
            }
        }
        if looks.glasses {
            // they go with the bridge of the nose
            face.add_at(template, Vec3::new(0.0, EYE.y + 0.006, 0.086), |mesh| mesh.append(&hair::glasses()));
        }
        for side in [1.0, -1.0] {
            let root = ear_root(side);
            let first = face.scalp.vertices.len();
            face.add_at(template, root, |mesh| ear_mesh(mesh, looks, side));
            let by = looks.likeness.moves(root);
            for v in &mut face.scalp.vertices[first..] {
                v.position = (Vec3::from(v.position) + by).into();
            }
        }
        face
    }

    fn add_at(&mut self, template: &Template, at: Vec3, draw: impl FnOnce(&mut MeshData)) {
        let (vertex, index) = (self.scalp.vertices.len(), self.scalp.indices.len());
        draw(&mut self.scalp);
        let cells = &template.cells;
        self.roots.push(Root {
            at,
            cell: cells.near(at, |_, _| true),
            seg3: cells.near(at, |s, _| s == 3).map(|(_, k)| k),
            vertices: vertex..self.scalp.vertices.len(),
            indices: index..self.scalp.indices.len(),
        });
    }

    /// Each tuft of hair by itself, its points in pairs across it to its tip, and the ears.
    pub(crate) fn tufts_and_ears(&self) -> (Vec<&[glengine_render::Vertex]>, [MeshData; 2]) {
        let (tufts, ears) = (&self.roots[..self.tufts], &self.roots[self.roots.len() - 2..]);
        let ear = |root: &Root| MeshData {
            vertices: self.scalp.vertices[root.vertices.clone()].to_vec(),
            indices: self.scalp.indices[root.indices.clone()].iter().map(|i| i - root.vertices.start as u32).collect(),
        };
        (tufts.iter().map(|root| &self.scalp.vertices[root.vertices.clone()]).collect(), [ear(&ears[0]), ear(&ears[1])])
    }

    /// What's on their head.
    pub(crate) fn hat(&self) -> MeshData {
        let mut hat = MeshData::default();
        for root in self.roots[self.tufts..self.roots.len() - 2].iter().filter(|root| root.vertices.len() == 4) {
            let base = hat.vertices.len() as u32;
            hat.vertices.extend(&self.scalp.vertices[root.vertices.clone()]);
            hat.indices.extend(self.scalp.indices[root.indices.clone()].iter().map(|i| i - root.vertices.start as u32 + base));
        }
        hat
    }

    pub(crate) fn append_scalp(&self, mesh: &mut MeshData, head: u32, owner: Option<impl Fn(Vec3, Option<(usize, usize)>, Option<usize>) -> Option<u32>>) {
        // A whole scalp can go on in one go. Once cut, each root has to find the piece it went with.
        let Some(owner) = owner else {
            let from = mesh.vertices.len();
            mesh.append(&self.scalp);
            for v in &mut mesh.vertices[from..] {
                v.bones = [head; 3];
            }
            return;
        };
        for root in &self.roots {
            let Some(bone) = owner(root.at, root.cell, root.seg3) else { continue };
            let base = mesh.vertices.len() as u32;
            mesh.vertices.extend(self.scalp.vertices[root.vertices.clone()].iter().map(|v| {
                glengine_render::Vertex { bones: [bone; 3], ..*v }
            }));
            mesh.indices.extend(self.scalp.indices[root.indices.clone()].iter().map(|i| i - root.vertices.start as u32 + base));
        }
    }
}

fn ear_root(side: f32) -> Vec3 {
    Vec3::new(0.066 * side, 1.634, 0.009)
}

/// The ridge falls away into cartilage on either side and at both ends.
fn ear_fold(at: Vec2, line: &[Vec2], width: f32) -> f32 {
    let off = line.windows(2).map(|pair| {
        let along = pair[1] - pair[0];
        let end = ((at - pair[0]).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        at.distance_squared(pair[0] + along * end)
    }).fold(f32::INFINITY, f32::min);
    (-off / width.powi(2)).exp()
}

fn ear_mesh(mesh: &mut MeshData, looks: &Looks, side: f32) {
    const RINGS: usize = 18;
    const SECTORS: usize = 40;
    let mut rng = Rng::new(looks.seed as u64 ^ 0xEA45);
    let (height, width) = (rng.range(0.93, 1.07), rng.range(0.92, 1.08));
    let tilt = Quat::from_rotation_x(-rng.range(12.0, 18.0).to_radians());
    let stand = rng.range(0.91, 1.11);
    let root = ear_root(side);
    let stem = [(-1.0, -18.0), (-7.0, -11.0), (-9.0, -2.0), (-9.0, 7.0), (-7.0, 15.0), (-4.0, 22.0)].map(|(z, y)| Vec2::new(z, y));
    let fork = [(-9.0, 5.0), (-5.0, 11.0), (1.0, 15.0), (6.0, 15.0)].map(|(z, y)| Vec2::new(z, y));
    let point = |r: f32, angle: usize, front: bool| {
        let (up, forward) = (angle as f32 * std::f32::consts::TAU / SECTORS as f32).sin_cos();
        let lower = (-up).max(0.0);
        // In mm in the plane of the ear. The lower end narrows and curls forward into the lobe.
        let y = 31.5 * up * r;
        let z = ((17.7 + 3.0 * up - 3.0 * lower * lower) * forward + 2.0 * lower * lower) * r;
        let round = (1.0 - r * r).sqrt();
        let bump = |u: f32, v: f32, w: f32, h: f32| (-((z - u) / w).powi(2) - ((y - v) / h).powi(2)).exp();
        let lobe = bump(2.0, -26.0, 7.0, 6.5);
        // The front edge joins the cheek. The back of the shell slopes away so it leaves room behind the rim.
        let plate = 2.0 + (13.0 - z) * 0.46;
        let relief = if front {
            let rim = 10.0 * (-((r - 0.91) / 0.09).powi(2)).exp()
                * (1.0 - 0.8 * forward.max(0.0).powi(3) * (1.0 - up).min(1.0)) * (1.0 - 0.88 * lower.powi(4));
            let at = Vec2::new(z, y);
            let inner = (4.7 * ear_fold(at, &stem, 2.8)).max(4.1 * ear_fold(at, &fork, 2.6));
            let concha = 4.6 * bump(4.0, -4.0, 7.0, 10.0);
            let tragus = 6.5 * bump(12.0, -5.0, 3.5, 5.2);
            2.4 + rim + inner + tragus + 5.5 * lobe - concha
        } else {
            -3.8 - 3.0 * lobe
        };
        root + tilt * Vec3::new(side * stand * (plate + round * relief), y * height, (z - 13.0) * width) * 0.001
    };
    // The concha and the back share the lip so the ear is rounded even in silhouette.
    let mut points: Vec<Vec3> = (0..SECTORS).map(|i| point(1.0, i, true)).collect();
    let mut triangles = Vec::new();
    for front in [true, false] {
        let mut triangle = |a, b, c| {
            triangles.push(if front == (side > 0.0) { [a, b, c] } else { [a, c, b] });
        };
        let mut outer = 0;
        for ring in (1..RINGS).rev() {
            let inner = points.len();
            points.extend((0..SECTORS).map(|i| point(ring as f32 / RINGS as f32, i, front)));
            for i in 0..SECTORS {
                let next = (i + 1) % SECTORS;
                triangle(outer + i, inner + i, outer + next);
                triangle(outer + next, inner + i, inner + next);
            }
            outer = inner;
        }
        let center = points.len();
        points.push(point(0.0, 0, front));
        for i in 0..SECTORS {
            triangle(outer + i, center, outer + (i + 1) % SECTORS);
        }
    }
    let mut normals = vec![Vec3::ZERO; points.len()];
    for &[i, j, k] in &triangles {
        let n = (points[j] - points[i]).cross(points[k] - points[i]);
        for at in [i, j, k] {
            normals[at] += n;
        }
    }
    let skin = Material { color: looks.skin, ..Material::SKIN };
    let base = mesh.vertices.len() as u32;
    for (p, n) in points.into_iter().zip(normals) {
        mesh.add_vertex(p, n.normalize(), skin);
    }
    mesh.indices.extend(triangles.into_iter().flatten().map(|i| base + i as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flesh::{self, man};

    #[test]
    fn the_eyes_sit_in_the_openings_not_in_front_of_them() {
        let anatomy = &man().insides.anatomy;
        // how far out the skin is at the top and bottom edges of the opening
        for y in [-OPENING.1, OPENING.1] {
            let rim = (0..200).map(|i| i as f32 * 0.0005 + 0.04).take_while(|&z| anatomy.depth(Vec3::new(EYE.x, EYE.y + y, z)) > 0.0).last().unwrap();
            assert!((rim - (EYE.z + EYEBALL)).abs() < 0.008, "the skin's at {rim}, the eye comes out to {}", EYE.z + EYEBALL);
        }
    }

    #[test]
    fn few_men_are_bald_and_no_way_of_wearing_hair_is_most_peoples() {
        let crowd = |man: bool| -> Vec<Looks> {
            let build = if man { Build::FIT_MAN } else { Build::WOMAN };
            (0..3000u64).map(|k| Looks::of(&build, 19.0 + 60.0 * (k as f32 / 3000.0).powf(1.3), k.wrapping_mul(0x9E37_79B9_7F4A_7C15))).collect()
        };
        for (man, crowd) in [(true, crowd(true)), (false, crowd(false))] {
            let mut styles: Vec<(Style, usize)> = Vec::new();
            for looks in &crowd {
                match styles.iter_mut().find(|(style, _)| *style == looks.style) {
                    Some((_, count)) => *count += 1,
                    None => styles.push((looks.style, 1)),
                }
            }
            let share = |style: Style| styles.iter().find(|s| s.0 == style).map_or(0.0, |s| s.1 as f32 / crowd.len() as f32);
            let bald = share(Style::Bald) + share(Style::Ring);
            assert!(if man { (0.02..0.08).contains(&bald) } else { bald == 0.0 }, "{bald} of them are bald: {styles:?}");
            assert!(styles.len() >= 5 && styles.iter().all(|s| (s.1 as f32) < 0.4 * crowd.len() as f32), "{styles:?}");
        }
    }

    #[test]
    fn they_blink_look_about_and_shut_their_eyes_unconscious() {
        let mut eyes = Eyes::new(4);
        let (mut blinks, mut shut) = (0, false);
        let mut moved = 0.0f32;
        for _ in 0..1800 {
            eyes.step(true, true, 0.0, None, 1.0 / 60.0);
            blinks += (eyes.lid > 0.8 && !shut) as usize;
            shut = eyes.lid > 0.8;
            moved = moved.max(eyes.gaze.angle_between(Quat::IDENTITY));
        }
        assert!((5..20).contains(&blinks), "{blinks} blinks in half a minute");
        assert!(moved > 0.05 && moved < 0.4, "looked {moved} rad away");
        for _ in 0..60 {
            eyes.step(true, false, 0.0, None, 1.0 / 60.0);
        }
        assert!(eyes.lid > 0.95);
    }

    #[test]
    fn ears_are_skin_shells_with_room_behind_them() {
        let anatomy = &man().insides.anatomy;
        let looks = Looks::new(52);
        for side in [1.0, -1.0] {
            let root = ear_root(side);
            let mut ear = MeshData::default();
            ear_mesh(&mut ear, &looks, side);
            let points = ear.vertices.iter().map(|v| Vec3::from(v.position));
            let (low, high) = points.clone().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
            assert!((0.058..0.070).contains(&(high.y - low.y)));
            assert!((0.032..0.044).contains(&(high.z - low.z)));
            assert!(anatomy.depth(root) > 0.0 && points.clone().any(|p| anatomy.depth(p) > 0.0));
            let back = points.min_by(|a, b| a.z.total_cmp(&b.z)).unwrap();
            assert!(anatomy.depth(back) < -0.008, "the back of the ear at {back} is too close to the head");
            assert!(ear.vertices.iter().all(|v| v.surface == Surface::Skin as u32 && Vec3::from(v.normal).is_normalized()));
            let volume: f32 = ear.indices.as_chunks::<3>().0.iter().map(|tri| {
                let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from(ear.vertices[i as usize].position) - root);
                a.dot(b.cross(c)) / 6.0
            }).sum();
            assert!(volume > 0.0);
        }
    }

    #[test]
    fn hair_and_ears_follow_their_roots_after_a_cut() {
        use crate::carve::{Carve, Shape};
        use crate::cells::Held;
        use crate::flesh::Piece;

        let mut person = flesh::tests::whole_flesh();
        (person.looks.style, person.looks.length) = (Style::Short, 0.025);
        std::sync::Arc::make_mut(&mut person.triangles).clear();
        let face = Features::new(&person.template, &person.looks);
        let hair = face.roots.iter().find(|root| root.at.x > 0.03 && root.at.y > 1.71).unwrap();
        let lost_hair = face.roots.iter().find(|root| root.at.x < -0.03 && root.at.y > 1.71).unwrap();
        let [ear, carved_ear] = &face.roots[face.roots.len() - 2..] else { unreachable!() };
        let bones = |mesh: &MeshData, root: &Root| {
            let tip = face.scalp.vertices[root.vertices.end - 1].position;
            mesh.vertices.iter().find(|v| v.position == tip).map(|v| v.bones)
        };

        let intact = person.mesh(&[]);
        for root in [hair, lost_hair, ear, carved_ear] {
            assert_eq!(bones(&intact, root), Some([3; 3]));
        }

        let piece = person.pieces.len();
        person.pieces.push(Piece { object: person.pieces[3].object, origin: Vec3::ZERO, segment: 3 });
        let cells = &person.template.cells;
        let mut held = Held::whole(cells, 3);
        let cell_at = |root: &Root| cells.near(root.at, |s, _| s == 3).unwrap().1;
        held.owner[cell_at(hair)] = piece as u16;
        held.owner[cell_at(ear)] = piece as u16;
        held.gone[cell_at(lost_hair)] = true;
        person.held[3] = Some(held);
        let path = vec![(carved_ear.at - Vec3::X * 0.01, 0.006), (carved_ear.at + Vec3::X * 0.01, 0.006)];
        person.record_carve(Carve::new(&person, &[3], None, Shape::Tunnel { path }, 1));
        assert!(person.owner(carved_ear.at, Some(3)).is_some() && person.spoiled(carved_ear.at));

        let damaged = person.mesh(&[]);
        assert_eq!(bones(&damaged, hair), Some([piece as u32; 3]));
        assert_eq!(bones(&damaged, ear), Some([piece as u32; 3]));
        assert_eq!(bones(&damaged, lost_hair), None);
        assert_eq!(bones(&damaged, carved_ear), None);
    }

    #[test]
    fn no_two_people_look_alike() {
        let looks: Vec<Looks> = (0..40).map(|s| Looks::new(s * 7919 + 3)).collect();
        let differ = looks.windows(2).filter(|w| w[0].skin.distance(w[1].skin) > 0.01 || w[0].hair.distance(w[1].hair) > 0.02).count();
        assert!(differ > 35);
        assert!(looks.iter().all(|l| l.skin.min_element() > 0.03 && l.skin.max_element() < 0.9));
    }
}
