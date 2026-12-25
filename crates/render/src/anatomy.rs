//! The insides of a body, painted wherever its flesh is cut open. Positions are in the standing
//! frame of a 1.75 m person: feet at the origin, facing +Z, their left towards +X. `gbuffer.wgsl`
//! evaluates the same forms per pixel, so the two must stay in step.

use bytemuck::{Pod, Zeroable};
use glam::{Quat, UVec3, Vec3, Vec4};

/// Skin is about 2.5 mm thick, and the fat under it around a centimeter on a lean adult's trunk.
pub const SKIN_DEPTH: f32 = 0.0025;
pub const FAT_DEPTH: f32 = 0.012;

/// How deep the fat goes at a point of the standing body: a lean man has 4 or 5 mm on the arms, shins and
/// head, 7 or 8 on the thighs and over a centimeter on the trunk.
pub fn fat_depth(p: Vec3) -> f32 {
    let step = |low: f32, high: f32, x: f32| {
        let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let up = 0.38 + 0.27 * step(0.46, 0.6, p.y) + 0.45 * step(0.85, 1.0, p.y) - 0.7 * step(1.44, 1.55, p.y);
    FAT_DEPTH * (up + (0.38 - up) * step(0.155, 0.175, p.x.abs()))
}

/// What fills the body at a point. The shader paints each one, mostly by how deep into its own part
/// the point is: bone has its cortex outside and marrow inside, a kidney its cortex, medulla and sinus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Tissue {
    Skin = 0,
    Fat = 1,
    Muscle = 2,
    Tendon = 3,
    /// Long-bone shaft: thick cortex round fatty yellow marrow.
    Bone = 4,
    /// Vertebrae, ribs, pelvis, skull: a thin cortex round red spongy bone.
    SpongyBone = 5,
    Cartilage = 6,
    /// Intervertebral disc: fibrous rings round a soft core.
    Disc = 7,
    Tooth = 8,
    /// Nerves and the spinal cord.
    Nerve = 9,
    /// Gray cortex folded over white matter.
    Brain = 10,
    /// Cerebrospinal fluid.
    Fluid = 11,
    /// Sclera round the vitreous.
    Eye = 12,
    Lens = 13,
    Heart = 14,
    /// Venous blood, in veins and the right heart.
    Blood = 15,
    /// Oxygenated blood, in arteries and the left heart. Visibly brighter.
    ArterialBlood = 16,
    Artery = 17,
    Vein = 18,
    Lung = 19,
    /// Trachea and bronchi: cartilage rings lined with mucosa.
    Airway = 20,
    Air = 21,
    Liver = 22,
    Gallbladder = 23,
    Stomach = 24,
    Spleen = 25,
    Kidney = 26,
    Pancreas = 27,
    /// Small intestine: loops packed in mesentery.
    Gut = 28,
    Colon = 29,
    Bladder = 30,
    Thyroid = 31,
    Tongue = 32,
    Esophagus = 33,
    /// The milk glands of a breast in their fibrous stroma, among its fat.
    Gland = 34,
    /// Blood spaces in a fibrous web: the corpora of the penis and clitoris and the bulbs beside the vagina.
    Erectile = 35,
    /// Tubules in lobules inside a tough white capsule.
    Testis = 36,
    /// The womb's thick smooth muscle round its lining.
    Uterus = 37,
    /// Follicles in a pale stroma.
    Ovary = 38,
}

#[derive(Clone, Copy, Debug)]
pub enum Form {
    /// A cone from `a` to `b` with ends rounded off by spheres of radius `ra` and `rb`. Equal radii
    /// make a capsule, equal ends a sphere.
    Cone { a: Vec3, b: Vec3, ra: f32, rb: f32 },
    Ellipsoid { center: Vec3, radii: Vec3, rotation: Quat },
}

impl Form {
    pub fn sphere(center: Vec3, radius: f32) -> Form {
        Form::Cone { a: center, b: center, ra: radius, rb: radius }
    }

    pub fn capsule(a: Vec3, b: Vec3, radius: f32) -> Form {
        Form::Cone { a, b, ra: radius, rb: radius }
    }

    pub fn ellipsoid(center: Vec3, radii: Vec3) -> Form {
        Form::Ellipsoid { center, radii, rotation: Quat::IDENTITY }
    }

    /// Signed distance to the surface, negative inside. Exact for cones; for ellipsoids it's
    /// Quilez's bound, which has the right sign everywhere and is close near the surface.
    pub fn distance(&self, p: Vec3) -> f32 {
        match *self {
            Form::Cone { a, b, ra, rb } => round_cone(p, a, b, ra, rb),
            Form::Ellipsoid { center, radii, rotation } => {
                let q = rotation.inverse() * (p - center);
                let k0 = (q / radii).length();
                let k1 = (q / (radii * radii)).length();
                if k1 < 1e-9 {
                    -radii.min_element()
                } else {
                    k0 * (k0 - 1.0) / k1
                }
            }
        }
    }

    /// A sphere round it: its middle and radius.
    pub fn bounds(&self) -> (Vec3, f32) {
        match *self {
            Form::Cone { a, b, ra, rb } => ((a + b) * 0.5, a.distance(b) * 0.5 + ra.max(rb)),
            Form::Ellipsoid { center, radii, .. } => (center, radii.max_element()),
        }
    }

    /// Less than `distance` is anywhere within `round` of `p`, for a glance to pass over what's nowhere near. An ellipsoid's isn't
    /// exact: it grows at least as fast as its smallest radius over its largest.
    pub fn at_least(&self, p: Vec3, round: f32) -> f32 {
        let (center, radius) = self.bounds();
        let off = p.distance(center) - round;
        match *self {
            Form::Cone { .. } => off - radius,
            Form::Ellipsoid { radii, .. } => radii.min_element() * (off / radius - 1.0),
        }
    }
}

/// Quilez's exact distance to a rounded cone, with its single square root.
fn round_cone(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let ba = b - a;
    let l2 = ba.length_squared();
    if l2 < 1e-12 {
        return p.distance(a) - ra.max(rb);
    }
    let rr = ra - rb;
    let a2 = l2 - rr * rr;
    let il2 = 1.0 / l2;
    let pa = p - a;
    let y = pa.dot(ba);
    let z = y - l2;
    let x2 = (pa * l2 - ba * y).length_squared();
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - rb;
    }
    if y.signum() * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - ra;
    }
    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - ra
}

/// The fat `forms` carry at `p`, each with its blend and its fat, mixed as a smooth minimum mixes what it's taken
/// from: all the nearer form's where they're further apart than the blend, half each where they meet.
fn blended_fat<'a>(p: Vec3, forms: impl Iterator<Item = (&'a Form, f32, f32)>) -> f32 {
    let (mut d, mut fat) = (f32::MAX, 0.0);
    for (form, blend, extra) in forms {
        let here = form.distance(p);
        let t = if blend > 0.0 { (0.5 + 0.5 * (d - here) / blend).clamp(0.0, 1.0) } else { (here < d) as u32 as f32 };
        fat += (extra - fat) * t;
        d = smooth_min(d, here, blend);
    }
    fat
}

/// Polynomial smooth minimum: `a` and `b` blended over a distance `k`.
fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

#[derive(Clone, Debug, Default)]
pub struct Anatomy {
    /// The outside of the body. Each form is blended into those before it over its own distance,
    /// so a limb can flow into the trunk while the fingers stay apart.
    pub outline: Vec<(Form, f32)>,
    /// For each form of the outline, the fat under the skin there beyond `fat_depth`'s, m, blended between forms as
    /// the outline is. A woman's hips and breasts carry more and a penis none; empty is none anywhere.
    pub fat: Vec<f32>,
    /// What's inside, first match wins, so a lumen goes before the wall round it.
    pub parts: Vec<(Form, Tissue)>,
}

impl Anatomy {
    /// How far `p` is under the skin; negative outside the body.
    pub fn depth(&self, p: Vec3) -> f32 {
        -self.outline.iter().fold(f32::MAX, |d, (form, blend)| smooth_min(d, form.distance(p), *blend))
    }

    /// The fat the outline's forms carry at `p` beyond `fat_depth`'s (see `fat`).
    pub fn fat_at(&self, p: Vec3) -> f32 {
        if self.fat.is_empty() {
            return 0.0;
        }
        blended_fat(p, self.outline.iter().zip(&self.fat).map(|((form, blend), fat)| (form, *blend, *fat)))
    }

    /// The first part `p` is in, if any.
    pub fn part_at(&self, p: Vec3) -> Option<Tissue> {
        self.parts.iter().find(|(form, _)| form.distance(p) < 0.0).map(|&(_, tissue)| tissue)
    }

    /// What's at `p`: the part it's in, or else skin, fat or muscle by how deep it is.
    pub fn tissue_at(&self, p: Vec3) -> Tissue {
        self.part_at(p).unwrap_or_else(|| match self.depth(p) {
            d if d < SKIN_DEPTH => Tissue::Skin,
            d if d < fat_depth(p) + self.fat_at(p) => Tissue::Fat,
            _ => Tissue::Muscle,
        })
    }

    /// The outline, then the parts in runs of up to `RUN`, each run behind a bounding sphere the
    /// shader can skip it by. The parts are listed region by region, so neighbors in the list are
    /// neighbors in the body and the spheres stay tight.
    pub(crate) fn gpu_parts(&self) -> (Vec<GpuPart>, Vec<GpuPart>) {
        const RUN: usize = 12;
        let fat = |i: usize| self.fat.get(i).copied().unwrap_or(0.0);
        let outline = self.outline.iter().enumerate().map(|(i, &(form, blend))| GpuPart { fat: fat(i), ..GpuPart::new(form, 0, blend) }).collect();
        let mut parts = Vec::with_capacity(self.parts.len() * (RUN + 1) / RUN);
        for run in self.parts.chunks(RUN) {
            let spheres: Vec<(Vec3, f32)> = run.iter().map(|(form, _)| form.bounds()).collect();
            let (lo, hi) = spheres.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &(c, r)| (lo.min(c - r), hi.max(c + r)));
            let center = (lo + hi) * 0.5;
            let radius = spheres.iter().map(|&(c, r)| c.distance(center) + r).fold(0.0, f32::max);
            parts.push(GpuPart { a: center.extend(radius), b: Vec4::ZERO, rotation: Vec4::ZERO, kind: GpuPart::BOUND, tissue: run.len() as u32, blend: 0.0, fat: 0.0 });
            parts.extend(run.iter().map(|&(form, tissue)| GpuPart::new(form, tissue as u32, 0.0)));
        }
        (outline, parts)
    }
}

/// An anatomy with a sphere round every form, so looking up a point only goes into the few it's near.
pub struct Bounded {
    outline: Vec<(Vec3, f32, Form, f32)>,
    /// `Anatomy::fat`, one for each of `outline`.
    fat: Vec<f32>,
    parts: Vec<(Vec3, f32, Form, Tissue)>,
    grid: Option<FormGrid>,
}

/// The outline forms that can change `Bounded::depth` anywhere in each cube of a grid, in order.
struct FormGrid {
    low: Vec3,
    size: UVec3,
    starts: Vec<u32>,
    forms: Vec<u16>,
}

impl FormGrid {
    const CELL: f32 = 0.02;

    /// Even skipping by spheres, a whole body's outline is a few hundred forms to go down for every point.
    /// `depth` only ever comes down: smooth_min is under both its sides, and every form's distance is under
    /// that to its middle (an ellipsoid's estimate too, by Cauchy-Schwarz). So once a cube is surely nearer the
    /// middles of earlier forms than a later one could reach, that one is skipped there by `depth` anyway.
    fn new(outline: &[(Vec3, f32, Form, f32)]) -> FormGrid {
        const SLACK: f32 = 0.001;
        let (lo, hi) = outline.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &(middle, radius, ..)| (lo.min(middle - radius), hi.max(middle + radius)));
        let low = lo - 0.1;
        let size = ((hi + 0.1 - low) / Self::CELL).ceil().as_uvec3();
        let mut starts = Vec::with_capacity((size.x * size.y * size.z) as usize + 1);
        let mut forms = Vec::new();
        for z in 0..size.z {
            for y in 0..size.y {
                for x in 0..size.x {
                    let (a, b) = (low + UVec3::new(x, y, z).as_vec3() * Self::CELL, low + UVec3::new(x + 1, y + 1, z + 1).as_vec3() * Self::CELL);
                    starts.push(forms.len() as u32);
                    let mut nearest = f32::MAX;
                    for (i, &(middle, radius, _, blend)) in outline.iter().enumerate() {
                        let near = (middle.clamp(a, b) - middle).length();
                        if near - radius < nearest + blend + SLACK {
                            forms.push(i as u16);
                        }
                        nearest = nearest.min((middle - a).abs().max((middle - b).abs()).length());
                    }
                }
            }
        }
        starts.push(forms.len() as u32);
        FormGrid { low, size, starts, forms }
    }

    fn at(&self, p: Vec3) -> Option<&[u16]> {
        let c = ((p - self.low) / Self::CELL).floor();
        if c.cmplt(Vec3::ZERO).any() || c.cmpge(self.size.as_vec3()).any() {
            return None;
        }
        let c = c.as_uvec3();
        let k = ((c.z * self.size.y + c.y) * self.size.x + c.x) as usize;
        Some(&self.forms[self.starts[k] as usize..self.starts[k + 1] as usize])
    }
}

impl Bounded {
    pub fn new(anatomy: &Anatomy) -> Bounded {
        let bound = |form: &Form| form.bounds();
        Bounded {
            outline: anatomy.outline.iter().map(|(form, blend)| (bound(form).0, bound(form).1, *form, *blend)).collect(),
            fat: anatomy.fat.clone(),
            parts: anatomy.parts.iter().map(|(form, tissue)| (bound(form).0, bound(form).1, *form, *tissue)).collect(),
            grid: None,
        }
    }

    /// The same, also gridded for an outline that's looked up so often it's worth it: depths come out the same.
    pub fn gridded(anatomy: &Anatomy) -> Bounded {
        let mut bounded = Bounded::new(anatomy);
        if bounded.outline.len() <= u16::MAX as usize {
            bounded.grid = Some(FormGrid::new(&bounded.outline));
        }
        bounded
    }

    /// The same as `Anatomy::depth`: a form further off than its blend past what's nearest changes nothing.
    pub fn depth(&self, p: Vec3) -> f32 {
        match self.grid.as_ref().and_then(|grid| grid.at(p)) {
            Some(forms) => Self::depth_over(p, forms.iter().map(|&i| &self.outline[i as usize])),
            None => Self::depth_over(p, self.outline.iter()),
        }
    }

    fn depth_over<'a>(p: Vec3, outline: impl Iterator<Item = &'a (Vec3, f32, Form, f32)>) -> f32 {
        let mut d = f32::MAX;
        for (middle, radius, form, blend) in outline {
            let reach = d + blend + radius;
            if d == f32::MAX || (reach > 0.0 && p.distance_squared(*middle) < reach * reach) {
                d = smooth_min(d, form.distance(p), *blend);
            }
        }
        -d
    }

    /// The same as `Anatomy::fat_at`. Forms that can't change the depth at `p` can't change the blend either.
    pub fn fat_at(&self, p: Vec3) -> f32 {
        if self.fat.is_empty() {
            return 0.0;
        }
        let near = |i: usize| {
            let (middle, radius, form, blend) = &self.outline[i];
            (p.distance(*middle) - radius < blend + 0.05).then_some((form, *blend, self.fat[i]))
        };
        match self.grid.as_ref().and_then(|grid| grid.at(p)) {
            Some(forms) => blended_fat(p, forms.iter().filter_map(|&i| near(i as usize))),
            None => blended_fat(p, (0..self.outline.len()).filter_map(near)),
        }
    }

    /// The same as `Anatomy::tissue_at`, given how deep `p` is.
    pub fn tissue_at(&self, p: Vec3, depth: f32) -> Tissue {
        let part = self.parts.iter().find(|(middle, radius, form, _)| p.distance_squared(*middle) < radius * radius && form.distance(p) < 0.0);
        part.map_or_else(
            || match depth {
                d if d < SKIN_DEPTH => Tissue::Skin,
                d if d < fat_depth(p) + self.fat_at(p) => Tissue::Fat,
                _ => Tissue::Muscle,
            },
            |part| part.3,
        )
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct GpuPart {
    /// Cone: `a` and its radius. Ellipsoid: center. Bound: center and radius.
    a: Vec4,
    /// Cone: `b` and its radius. Ellipsoid: radii.
    b: Vec4,
    rotation: Vec4,
    kind: u32,
    /// Bound: how many parts it covers.
    tissue: u32,
    blend: f32,
    /// Outline: the fat under the skin it carries (see `Anatomy::fat`).
    fat: f32,
}

impl GpuPart {
    const CONE: u32 = 0;
    const ELLIPSOID: u32 = 1;
    const BOUND: u32 = 2;

    fn new(form: Form, tissue: u32, blend: f32) -> GpuPart {
        let (a, b, rotation, kind) = match form {
            Form::Cone { a, b, ra, rb } => (a.extend(ra), b.extend(rb), Vec4::ZERO, GpuPart::CONE),
            Form::Ellipsoid { center, radii, rotation } => (center.extend(0.0), radii.extend(0.0), Vec4::from(rotation), GpuPart::ELLIPSOID),
        };
        GpuPart { a, b, rotation, kind, tissue, blend, fat: 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cone_distance_matches_capsule_and_sphere() {
        let capsule = Form::capsule(Vec3::ZERO, Vec3::Y, 0.1);
        assert!((capsule.distance(Vec3::new(0.3, 0.5, 0.0)) - 0.2).abs() < 1e-5);
        assert!((capsule.distance(Vec3::new(0.0, 1.5, 0.0)) - 0.4).abs() < 1e-5);
        assert!((capsule.distance(Vec3::new(0.0, 0.5, 0.0)) + 0.1).abs() < 1e-5);
        let sphere = Form::sphere(Vec3::X, 0.5);
        assert!((sphere.distance(Vec3::ZERO) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn tapered_cone_has_its_radii_at_the_ends() {
        let cone = Form::Cone { a: Vec3::ZERO, b: Vec3::Y, ra: 0.2, rb: 0.05 };
        assert!((cone.distance(Vec3::new(0.0, -0.3, 0.0)) - 0.1).abs() < 1e-5);
        assert!((cone.distance(Vec3::new(0.0, 1.15, 0.0)) - 0.1).abs() < 1e-5);
        assert!(cone.distance(Vec3::new(0.15, 0.1, 0.0)) < 0.0);
        assert!(cone.distance(Vec3::new(0.15, 0.9, 0.0)) > 0.0);
    }

    #[test]
    fn rotated_ellipsoid() {
        let form = Form::Ellipsoid { center: Vec3::ZERO, radii: Vec3::new(0.3, 0.1, 0.1), rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) };
        assert!(form.distance(Vec3::new(0.0, 0.25, 0.0)) < 0.0);
        assert!(form.distance(Vec3::new(0.25, 0.0, 0.0)) > 0.0);
        assert!(form.distance(Vec3::new(0.0, 0.3, 0.0)).abs() < 1e-4);
    }

    #[test]
    fn bounds_change_nothing() {
        let anatomy = Anatomy {
            outline: vec![(Form::sphere(Vec3::ZERO, 0.1), 0.0), (Form::capsule(Vec3::Y * 0.1, Vec3::Y * 0.5, 0.05), 0.04), (Form::ellipsoid(Vec3::X * 0.12, Vec3::new(0.08, 0.05, 0.06)), 0.03)],
            fat: Vec::new(),
            parts: vec![(Form::sphere(Vec3::Y * 0.3, 0.02), Tissue::Bone)],
        };
        let quick = Bounded::new(&anatomy);
        for i in 0..4000 {
            let p = Vec3::new((i % 20) as f32, (i / 20 % 20) as f32 * 2.0, (i / 400) as f32) * 0.02 - Vec3::new(0.2, 0.2, 0.1);
            let depth = anatomy.depth(p);
            assert!((quick.depth(p) - depth).abs() < 1e-5, "{p}: {depth} but {}", quick.depth(p));
            assert_eq!(quick.tissue_at(p, depth), anatomy.tissue_at(p));
        }
    }

    #[test]
    fn first_part_wins_and_depth_picks_the_layers() {
        let anatomy = Anatomy {
            outline: vec![(Form::sphere(Vec3::ZERO, 0.1), 0.0)],
            fat: Vec::new(),
            parts: vec![(Form::sphere(Vec3::ZERO, 0.01), Tissue::Blood), (Form::sphere(Vec3::ZERO, 0.02), Tissue::Artery)],
        };
        assert_eq!(anatomy.tissue_at(Vec3::ZERO), Tissue::Blood);
        assert_eq!(anatomy.tissue_at(Vec3::X * 0.015), Tissue::Artery);
        assert_eq!(anatomy.tissue_at(Vec3::X * 0.05), Tissue::Muscle);
        assert_eq!(anatomy.tissue_at(Vec3::X * 0.096), Tissue::Fat);
        assert_eq!(anatomy.tissue_at(Vec3::X * 0.099), Tissue::Skin);
    }

    #[test]
    fn fat_a_form_carries_lies_under_its_own_skin_and_blends_where_forms_meet() {
        // two balls side by side well up off the feet, where `fat_depth` is the trunk's 13 mm; the right one carries 2 cm
        // more fat
        let (left, right) = (Vec3::new(-0.15, 1.2, 0.0), Vec3::new(0.15, 1.2, 0.0));
        let anatomy = Anatomy {
            outline: vec![(Form::sphere(left, 0.12), 0.0), (Form::sphere(right, 0.12), 0.06)],
            fat: vec![0.0, 0.02],
            parts: Vec::new(),
        };
        let quick = Bounded::gridded(&anatomy);
        let deep = |at: Vec3| at + Vec3::Y * (0.12 - 0.025);
        assert_eq!(anatomy.tissue_at(deep(left)), Tissue::Muscle);
        assert_eq!(anatomy.tissue_at(deep(right)), Tissue::Fat);
        assert!((anatomy.fat_at(right) - 0.02).abs() < 1e-6 && anatomy.fat_at(left).abs() < 1e-6);
        let between = anatomy.fat_at(Vec3::new(0.0, 1.2, 0.0));
        assert!(between > 0.002 && between < 0.018, "{between}");
        for p in [deep(left), deep(right), Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.05, 1.25, 0.03)] {
            assert!((quick.fat_at(p) - anatomy.fat_at(p)).abs() < 1e-6, "{p}");
        }
    }
}
