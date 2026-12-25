//! Raised letters: each stroke of `glengine::render::lettering`'s pen made into a small solid bar, so a sign has real depth, and for
//! signs that have letters of their own, those cut out whole.

use glengine::glam::{Vec2, Vec3};
use glengine::render::lettering::{advance, letter};
use glengine::render::{Material, MeshData, Print, Surface};

/// The shop's red and blue, dim enough that they keep their colour once they're on the screen.
pub const RED_LIT: Material = Material::new(Vec3::new(0.125, 0.0018, 0.0022), 0.97, 0.0, Surface::Lamp);
pub const BLUE_LIT: Material = Material::new(Vec3::new(0.0008, 0.0032, 0.095), 0.97, 0.0, Surface::Lamp);
/// White letters lit from inside, on a dark board.
pub const WHITE_LIT: Material = Material::new(Vec3::new(0.27, 0.262, 0.235), 0.97, 0.0, Surface::Lamp);
const WHITE_FACE: Material = Material::new(Vec3::new(0.19, 0.195, 0.2), 0.97, 0.0, Surface::Lamp);
const YELLOW_FACE: Material = Material::new(Vec3::new(0.17, 0.12, 0.0015), 0.97, 0.0, Surface::Lamp);
const EDGE: Material = Material::new(Vec3::new(0.01, 0.01, 0.011), 0.45, 0.0, Surface::Plain);

/// Where a line of letters stands and how big they are: `at` is the left end of the baseline, `right` and `up` unit vectors in
/// the sign's plane, and the letters stand `depth` out of it (towards `right` x `up`).
#[derive(Clone, Copy)]
pub struct Line {
    pub at: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub height: f32,
    /// How far the tops lean to the right, as a share of the height: 0.2 is a fair italic.
    pub slant: f32,
    /// The pen's width as a share of the height.
    pub weight: f32,
    pub depth: f32,
}

impl Line {
    pub fn facing(at: Vec3, right: Vec3, height: f32) -> Line {
        Line { at, right, up: Vec3::Y, height, slant: 0.0, weight: 0.14, depth: 0.08 * height.max(0.4) }
    }

    fn out(&self) -> Vec3 {
        self.right.cross(self.up).normalize()
    }

    /// Where a point of a letter one high lands.
    fn place(&self, p: Vec2, from: f32) -> Vec3 {
        self.at + self.right * (from + p.x + self.slant * p.y) * self.height + self.up * p.y * self.height
    }
}

/// A flat four-cornered face, whichever way round its corners come.
pub fn face(mesh: &mut MeshData, mut points: [Vec3; 4], normal: Vec3, material: Material) {
    if (points[1] - points[0]).cross(points[2] - points[0]).dot(normal) < 0.0 {
        points.reverse();
    }
    mesh.add_polygon(&points, normal, material);
}

/// One bar from `a` to `b` in the plane, its front `out` from the plane and its back flat against it.
fn bar(mesh: &mut MeshData, a: Vec3, b: Vec3, half: f32, out: Vec3, depth: f32, material: Material) {
    let along = (b - a).normalize_or_zero();
    if along == Vec3::ZERO {
        return;
    }
    // ends run on by a little so bars meeting at an angle leave no notch
    let (a, b) = (a - along * half * 0.7, b + along * half * 0.7);
    let side = out.cross(along).normalize() * half;
    let lift = out * depth;
    face(mesh, [a - side + lift, b - side + lift, b + side + lift, a + side + lift], out, material);
    face(mesh, [a - side, b - side, b - side + lift, a - side + lift], -side.normalize(), material);
    face(mesh, [a + side, b + side, b + side + lift, a + side + lift], side.normalize(), material);
    face(mesh, [a - side, a + side, a + side + lift, a - side + lift], -along, material);
    face(mesh, [b - side, b + side, b + side + lift, b - side + lift], along, material);
}

/// Sets `text` as raised letters; the width it comes out, m.
pub fn letters(mesh: &mut MeshData, text: &str, line: Line, material: Material) -> f32 {
    let (out, half) = (line.out(), 0.5 * line.weight * line.height);
    let mut from = 0.0;
    for c in text.chars() {
        let glyph = letter(c);
        for [a, b] in &glyph.lengths {
            bar(mesh, line.place(*a, from), line.place(*b, from), half, out, line.depth, material);
        }
        from += advance(&glyph);
    }
    (from - 0.2).max(0.0) * line.height
}

/// How wide `text` comes out at `height`.
pub fn width(text: &str, height: f32) -> f32 {
    glengine::render::lettering::text_width(text) * height
}

/// A flat bar of colour, `thick` out of the plane.
pub fn strip(mesh: &mut MeshData, (from, to): (Vec3, Vec3), across: f32, up: Vec3, out: Vec3, thick: f32, material: Material) {
    let half = up * across * 0.5;
    let lift = out * thick;
    face(mesh, [from - half + lift, to - half + lift, to + half + lift, from + half + lift], out, material);
    face(mesh, [from + half, to + half, to + half + lift, from + half + lift], up, material);
    face(mesh, [from - half, to - half, to - half + lift, from - half + lift], -up, material);
    face(mesh, [from - half, from + half, from + half + lift, from - half + lift], (from - to).normalize_or_zero(), material);
    face(mesh, [to - half, to + half, to + half + lift, to - half + lift], (to - from).normalize_or_zero(), material);
}

/// Alphabets cut out whole instead of drawn with a pen, for signs whose strokes go from thick to thin. A letter's shapes come one after
/// another between slashes, in a box one high from the line it stands on. Each is an outline in runs, `l` straight from point to point and
/// `s` curving smoothly through them, the next run going on from where the last ended; a hole is run round too, on the way back to
/// where the outline began. After the letter comes how far on the next one starts.
type Alphabet = [(char, f32, &'static str)];

/// The shop's own name, off photograph 40 flattened: heavy serif capitals, and "extra" as if it were done with a broad brush.
#[rustfmt::skip]
const TESCO: [(char, f32, &str); 12] = [
    ('T', 1.09, "l 0 1 1 1 1 .74;s 1 .74 .95 .77 .86 .8 .75 .82 .61 .84;l .61 .84 .61 .07 .64 0 .34 0 .37 .07 .37 .84;s .37 .84 .24 .82 .14 .8 .05 .77 0 .74"),
    ('E', 0.82, "l 0 .99 .71 1 .71 .74;s .71 .74 .65 .78 .56 .81 .42 .83 .27 .84;l .27 .84 .27 .59;s .27 .59 .44 .59 .57 .61;l .57 .61 .57 .38;s .57 .38 .52 .42 .42 .44 .27 .44;l .27 .44 .27 .17;s .27 .17 .44 .18 .59 .2 .7 .24 .77 .27;l .77 .27 .76 0 0 0 .02 .08 .02 .91"),
    ('S', 0.92, "s .81 .99 .67 1.02 .47 1.05 .25 1.02 .08 .91 .01 .76 .04 .62 .18 .52 .42 .44 .57 .38 .62 .29 .57 .2 .44 .16 .29 .17 .16 .21 .02 .27;l .02 .27 .02 .01;s .02 .01 .18 -.04 .42 -.06 .67 -.02 .82 .1 .87 .27 .81 .42 .67 .53 .45 .6 .3 .66 .25 .74 .29 .81 .42 .85 .57 .84 .71 .8 .81 .74"),
    ('C', 1.00, "s .92 1.01 .72 1.05 .53 1.06 .28 1.01 .09 .84 0 .54 .05 .26 .23 .05 .53 -.05 .75 -.04 .94 -.01;l .94 -.01 .94 .28;s .94 .28 .82 .2 .65 .15 .48 .18 .34 .33 .31 .54 .36 .74 .5 .85 .65 .86 .8 .83 .92 .74"),
    ('O', 1.69, "s .56 1.06 .82 1.01 1.03 .84 1.13 .5 1.05 .2 .87 .01 .56 -.06 .26 0 .06 .2 0 .5 .09 .82 .3 1.01 .56 1.06;s .56 .87 .38 .81 .29 .67 .27 .5 .3 .32 .4 .18 .56 .13 .72 .18 .82 .32 .85 .5 .83 .67 .74 .81 .56 .87"),
    ('e', 0.79, "s .75 .26 .69 .12 .52 -.02 .28 -.06 .08 .01 0 .21 .02 .49 .16 .81 .35 1 .58 1.06 .76 1 .8 .86 .72 .67 .52 .53 .23 .43;l .23 .43 .28 .57;s .28 .57 .45 .64 .56 .75 .58 .87 .52 .94 .43 .91 .34 .78 .28 .57;l .28 .57 .23 .43;s .23 .43 .22 .3 .27 .18 .39 .13 .55 .17 .69 .27"),
    ('x', 0.92, "s .08 .53 .11 .69 .22 .81 .36 .81 .44 .7 .5 .46 .56 .2 .62 .12 .7 .15 .77 .25;l .77 .25 .83 .25;s .83 .25 .8 .11 .71 -.02 .57 -.08 .42 -.05 .34 .07 .27 .35 .22 .57 .19 .61 .15 .53/s .84 .67 .8 .79 .68 .81 .56 .74 .39 .51 .22 .23 .15 .12 .07 .2 0 .16 0 .04 .06 -.06 .2 -.05 .33 .09 .46 .3 .61 .54 .7 .63 .79 .58 .84 .67"),
    ('t', 0.58, "l .26 1.02 .41 1.05 .36 .79 .55 .79 .52 .67 .32 .67;s .32 .67 .26 .35 .23 .17 .28 .11 .35 .16 .41 .25;l .41 .25 .47 .25;s .47 .25 .42 .07 .3 -.05 .14 -.08 .04 0 .03 .14 .08 .42 .14 .67;l .14 .67 0 .67 .03 .79 .17 .79"),
    ('r', 0.54, "s 0 .53 .04 .68 .15 .79 .27 .81 .35 .77 .34 .67 .44 .76 .54 .81 .63 .8 .66 .7 .61 .57;l .61 .57 .55 .58;s .55 .58 .5 .62 .42 .59 .34 .45 .28 .18 .24 -.06;l .24 -.06 .01 -.07;s .01 -.07 .06 .14 .14 .42 .16 .59 .13 .63 .07 .53"),
    ('a', 0.82, "s .76 .85 .6 .81 .49 .81 .27 .73 .09 .51 0 .25 .02 .04 .14 -.07 .31 -.04 .45 .1 .47 -.02 .58 -.08 .71 -.02 .79 .12 .82 .25;l .82 .25 .76 .25;s .76 .25 .71 .18 .66 .16 .65 .23 .68 .49 .76 .85;l .76 .85 .52 .69;s .52 .69 .38 .62 .27 .44 .22 .23 .27 .12 .36 .18 .46 .35 .52 .56 .52 .69;l .52 .69 .76 .85"),
    ('p', 0.88, "s 0 .53 .04 .68 .15 .79 .27 .81 .35 .77 .37 .69 .48 .79 .62 .82 .76 .74 .83 .56 .8 .32 .67 .1 .48 -.05 .28 -.05;l .28 -.05 .3 .09;s .3 .09 .42 .09 .54 .22 .62 .44 .6 .61 .5 .66 .4 .56 .33 .34 .3 .09;l .3 .09 .28 -.05 .19 -.42 -.05 -.42;s -.05 -.42 .03 -.05 .12 .36 .16 .59 .13 .63 .07 .53"),
    ('s', 0.7, "s .68 .78 .59 .81 .45 .83 .28 .81 .15 .72 .09 .6 .09 .49 .18 .41 .35 .35 .45 .3 .48 .23 .43 .16 .33 .13 .23 .13 .14 .17 .04 .21;l .04 .21 .02 .01;s .02 .01 .13 -.03 .3 -.05 .48 -.02 .6 .08 .65 .21 .63 .33 .54 .42 .39 .47 .28 .52 .26 .58 .29 .64 .39 .67 .5 .66 .59 .63 .66 .58"),
];

/// Subway's slab of a sans, upright here, with an arrow out of the S one way and out of the Y the other.
#[rustfmt::skip]
const SUBWAY: [(char, f32, &str); 6] = [
    ('S', 0.72, "s .64 .74 .63 .9 .5 1 .3 1.01 .1 .94 .01 .76 .07 .56 .24 .45 .35 .38 .36 .3 .3 .25 .2 .25;l .2 .25 -.12 .25 -.12 .37 -.36 .1 -.12 -.16 -.12 -.02 .28 -.02;s .28 -.02 .5 .03 .64 .18 .65 .36 .56 .52 .38 .63 .3 .69 .3 .75 .35 .77 .37 .74"),
    ('U', 0.74, "l 0 1 .29 1 .29 .34;s .29 .34 .3 .27 .345 .25 .39 .27 .4 .34;l .4 .34 .4 1 .69 1 .69 .34;s .69 .34 .64 .12 .5 0 .345 -.02 .19 0 .05 .12 0 .34"),
    ('B', 0.72, "l 0 0 0 1 .36 1;s .36 1 .57 .95 .65 .78 .62 .62 .5 .53 .65 .45 .69 .27 .6 .07 .38 0;l .38 0 0 0 .28 .2 .28 .4 .34 .4;s .34 .4 .41 .37 .42 .3 .4 .22 .34 .2;l .34 .2 .28 .2 0 0 .28 .62 .28 .8 .33 .8;s .33 .8 .39 .78 .4 .71 .38 .64 .33 .62;l .33 .62 .28 .62"),
    ('W', 1.05, "l 0 1 .27 1 .34 .44 .44 1 .68 1 .76 .44 .85 1 1.12 1 .92 0 .64 0 .55 .5 .45 0 .17 0"),
    ('A', 0.68, "l 0 0 .2 1 .54 1 .74 0 .45 0 .43 .16 .3 .16 .33 .36 .4 .36 .367 .7 .33 .36 .3 .16 .28 0"),
    ('Y', 1.0, "l 0 1 .29 1 .37 .66 .5 1.02 .68 1.1 .6 1.25 1.02 1.2 .86 .82 .8 .96 .7 .9 .52 .38 .52 0 .23 0 .23 .38"),
];

/// The Crown Centre's: thin wedges for serifs, a round E and an R with its bowl tucked up high (photograph 20).
#[rustfmt::skip]
const CROWN: [(char, f32, &str); 9] = [
    ('C', 0.89, "l .88 .7 .88 1 .84 1;s .84 1 .82 .96 .72 .98 .52 1.02 .28 .94 .06 .74 0 .5 .06 .24 .26 .05 .5 -.02 .72 .02 .89 .13;l .89 .13 .89 .36 .85 .36;s .85 .36 .76 .2 .58 .13 .38 .17 .23 .33 .19 .52 .24 .72 .4 .88 .56 .9 .74 .84 .84 .7"),
    ('R', 0.88, "l 0 0 .36 0 .36 .035 .275 .06 .275 1 0 1 0 .965 .085 .94 .085 .06 0 .035/l .27 1 .4 1;s .4 1 .62 .95 .71 .77 .62 .58 .4 .5;l .4 .5 .27 .5 .27 .6 .38 .6;s .38 .6 .5 .65 .53 .76 .49 .87 .38 .9;l .38 .9 .27 .9/l .36 .54 .54 .54 .84 .05 .92 .035 .92 0 .68 0"),
    ('O', 1.03, "s .515 1.01 .8 .93 1 .7 1.03 .5 1 .3 .8 .07 .515 -.01 .23 .07 .03 .3 0 .5 .03 .7 .23 .93 .515 1.01;s .515 .88 .33 .83 .21 .66 .19 .5 .21 .34 .33 .17 .515 .12 .7 .17 .82 .34 .84 .5 .82 .66 .7 .83 .515 .88"),
    ('W', 1.27, "l .03 1 .24 1 .47 .16 .4 -.02 .36 -.02/l .37 0 .45 0 .72 1 .6 1/l .53 1 .74 1 .95 .16 .89 -.02 .85 -.02/l .86 0 .94 0 1.2 1 1.08 1/l 0 1 .3 1 .3 .965 0 .965/l 1.02 1 1.27 1 1.27 .965 1.02 .965"),
    ('N', 0.79, "l .07 0 .18 0 .18 1 .07 1/l .07 1 .27 1 .73 0 .53 0/l .61 0 .72 0 .72 1 .61 1/l 0 0 .25 0 .25 .035 0 .035/l .54 1 .79 1 .79 .965 .54 .965/l 0 1 .1 1 .1 .965 0 .965"),
    ('E', 0.86, "l .84 .7 .84 1 .8 1;s .8 1 .78 .96 .7 .98 .52 1.02 .28 .94 .06 .74 0 .5 .06 .24 .26 .05 .5 -.02 .7 .02 .86 .13;l .86 .13 .86 .34 .82 .34;s .82 .34 .74 .2 .58 .13 .38 .17 .23 .33 .19 .52 .24 .72 .4 .88 .56 .9 .72 .84 .8 .7/l .18 .56 .6 .56 .64 .64 .68 .64 .68 .38 .64 .38 .6 .46 .18 .46"),
    ('T', 0.72, "l .27 0 .45 0 .45 1 .27 1/l 0 1 .72 1 .72 .78 .68 .78 .64 .89 .08 .89 .04 .78 0 .78/l .19 0 .53 0 .53 .035 .19 .035"),
    ('H', 0.8, "l .09 0 .26 0 .26 1 .09 1/l .54 0 .71 0 .71 1 .54 1/l .26 .46 .54 .46 .54 .56 .26 .56/l 0 0 .35 0 .35 .035 0 .035/l .45 0 .8 0 .8 .035 .45 .035/l 0 1 .35 1 .35 .965 0 .965/l .45 1 .8 1 .8 .965 .45 .965"),
    ('.', 0.2, "s .1 .6 .17 .57 .2 .5 .17 .43 .1 .4 .03 .43 0 .5 .03 .57 .1 .6"),
];

/// The outlines of one letter and how far on the next starts, or a space.
fn cut(alphabet: &Alphabet, c: char) -> (Vec<Vec<Vec2>>, f32) {
    let Some((_, on, shapes)) = alphabet.iter().find(|letter| letter.0 == c) else { return (Vec::new(), 1.0) };
    let outline = |shape: &str| {
        let mut outline: Vec<Vec2> = Vec::new();
        for run in shape.split(';') {
            let numbers: Vec<f32> = run.split_ascii_whitespace().skip(1).map(|w| w.parse().unwrap_or(0.0)).collect();
            let points: Vec<Vec2> = numbers.as_chunks::<2>().0.iter().map(|&p| Vec2::from(p)).collect();
            if run.starts_with('l') {
                outline.extend(points);
                continue;
            }
            let at = |k: isize| points[k.clamp(0, points.len() as isize - 1) as usize];
            for k in 0..points.len() as isize - 1 {
                let [a, b, c, d] = [at(k - 1), at(k), at(k + 1), at(k + 2)];
                outline.extend([0.0f32, 0.34, 0.67].map(|t| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t)));
            }
            outline.push(at(points.len() as isize));
        }
        outline.dedup_by(|a, b| a.distance_squared(*b) < 1e-8);
        if outline.len() > 1 && outline[0].distance_squared(outline[outline.len() - 1]) < 1e-8 {
            outline.pop();
        }
        outline
    };
    (shapes.split('/').map(outline).collect(), *on)
}

/// Raises the outline of a letter out of the plane it's in, `place` saying where its points are: its face in one stuff and its sides in
/// another.
fn raise(mesh: &mut MeshData, outline: &[Vec2], place: impl Fn(Vec2) -> Vec3, out: Vec3, depth: f32, [front, side]: [Material; 2]) {
    let lift = out * depth;
    let points: Vec<Vec3> = outline.iter().map(|&p| place(p)).collect();
    let flat: Vec<(f32, f32)> = outline.iter().map(|p| (p.x, p.y)).collect();
    for [a, b, c] in super::scene::triangulate(&flat) {
        let mut corners = [points[a] + lift, points[b] + lift, points[c] + lift];
        if (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(out) < 0.0 {
            corners.reverse();
        }
        mesh.add_polygon(&corners, out, front);
    }
    // which side of its edges is outside depends on which way round it goes
    let area: f32 = (0..outline.len()).map(|k| outline[k].perp_dot(outline[(k + 1) % outline.len()])).sum();
    for k in 0..points.len() {
        let (a, b) = (points[k], points[(k + 1) % points.len()]);
        face(mesh, [a, b, b + lift, a + lift], (b - a).cross(out).normalize_or_zero() * area.signum(), side);
    }
}

/// Raises a line of an alphabet's letters, `gap` of their height apart; how wide it comes out, m.
fn spell(mesh: &mut MeshData, alphabet: &Alphabet, text: &str, line: Line, gap: f32, stuff: [Material; 2]) -> f32 {
    let mut from = 0.0;
    for c in text.chars() {
        let (shapes, on) = cut(alphabet, c);
        for shape in &shapes {
            raise(mesh, shape, |p| line.place(p, from), line.out(), line.depth, stuff);
        }
        from += on + gap;
    }
    (from - gap) * line.height
}

/// Prints the same, its line's left end at `at`, each letter `tall` high and drawn `wide` times as wide; how long it comes out.
#[allow(clippy::too_many_arguments)]
fn stamp(print: &mut Print, alphabet: &Alphabet, text: &str, at: Vec2, tall: f32, wide: f32, gap: f32, color: Vec3) -> f32 {
    let mut from = 0.0;
    for c in text.chars() {
        let (shapes, on) = cut(alphabet, c);
        for shape in &shapes {
            let points: Vec<Vec2> = shape.iter().map(|p| at + Vec2::new((p.x + from) * wide, -p.y) * tall).collect();
            print.polygon(&points, color);
        }
        from += on + gap;
    }
    (from - gap) * tall * wide
}

/// Where the flashes under the name are, for capitals one high: the first of the five under TESCO, how far on the next is, and the one
/// under "extra", each by its bottom left corner and its size, leaning as far over as it's high.
const FLASH: Vec2 = Vec2::new(0.673, 0.298);
const FLASHES: [Vec2; 2] = [Vec2::new(0.0, -0.544), Vec2::new(6.81, -0.57)];
const FLASH_PITCH: f32 = 0.995;

fn flash(k: usize) -> [Vec2; 4] {
    let low = if k < 5 { FLASHES[0] + Vec2::X * FLASH_PITCH * k as f32 } else { FLASHES[1] };
    [low, low + Vec2::X * FLASH.x, low + Vec2::new(FLASH.x + 0.27, FLASH.y), low + Vec2::new(0.27, FLASH.y)]
}

/// How wide "TESCO extra" is, and "TESCO" by itself, for capitals one high.
pub const EXTRA_WIDE: f32 = 9.13;
const TESCO_WIDE: f32 = 4.96;

/// The "TESCO extra" sign: red serif capitals over five slanted blue flashes, then a brushed blue "extra" with one red flash under it.
/// `at` is the left end of its baseline and `height` the capitals', and it shines `glow` times as bright as it needs to by day: the eye's
/// less wide open under the mall's lamps than it is in the street.
pub fn tesco_extra(mesh: &mut MeshData, at: Vec3, right: Vec3, height: f32, glow: f32) {
    let [red, blue] = [RED_LIT, BLUE_LIT].map(|stuff| Material { color: stuff.color * glow, ..stuff });
    let line = Line { depth: 0.11 * height, ..Line::facing(at, right, height) };
    let tesco = spell(mesh, &TESCO, "TESCO", line, 0.0, [red; 2]);
    spell(mesh, &TESCO, "extra", Line { at: at + right * tesco, ..line }, 0.0, [blue; 2]);
    for k in 0..6 {
        let stuff = if k < 5 { blue } else { red };
        raise(mesh, &flash(k), |p| line.place(p, 0.0), line.out(), line.depth, [stuff; 2]);
    }
}

/// "TESCO express" as it's over their small shops: the same capitals and flashes, and a blue "express" with nothing under it, a word's
/// gap on. `at` is the left end of its baseline.
pub fn tesco_express(mesh: &mut MeshData, at: Vec3, right: Vec3, height: f32) {
    let line = Line { depth: 0.09 * height, ..Line::facing(at, right, height) };
    let tesco = spell(mesh, &TESCO, "TESCO", line, 0.0, [RED_LIT; 2]);
    spell(mesh, &TESCO, "express", Line { at: at + right * (tesco + 0.35 * height), ..line }, 0.0, [BLUE_LIT; 2]);
    for k in 0..5 {
        raise(mesh, &flash(k), |p| line.place(p, 0.0), line.out(), line.depth, [BLUE_LIT; 2]);
    }
}

/// How wide that is for capitals one high: `TESCO_WIDE`, the gap and seven small letters.
pub const EXPRESS_WIDE: f32 = TESCO_WIDE + 0.35 + 0.79 + 0.92 + 0.88 + 0.54 + 0.79 + 0.7 + 0.7;

/// "TESCO" printed over its flashes, `tall` high from `at`, its top left, and how long it came out.
pub fn tesco_print(print: &mut Print, at: Vec2, tall: f32, wide: f32, red: Vec3, blue: Vec3) -> f32 {
    let wide = wide * 0.9;
    let foot = at + Vec2::Y * tall;
    stamp(print, &TESCO, "TESCO", foot, tall, wide, 0.0, red);
    for k in 0..5 {
        print.polygon(&flash(k).map(|p| foot + Vec2::new(p.x * wide, -p.y) * tall), blue);
    }
    TESCO_WIDE * tall * wide
}

/// The same with "extra" after it.
pub fn extra_print(print: &mut Print, at: Vec2, tall: f32, wide: f32, red: Vec3, blue: Vec3) {
    let tesco = tesco_print(print, at, tall, wide, red, blue);
    let foot = at + Vec2::Y * tall;
    stamp(print, &TESCO, "extra", foot + Vec2::X * (tesco + 0.6 * tall * wide * 0.9), tall, wide * 0.9, 0.0, blue);
    print.polygon(&flash(5).map(|p| foot + Vec2::new(p.x * wide * 0.9, -p.y) * tall), red);
}

/// "SUBWAY", its first half white and its second yellow, in letters with deep black sides; its middle at `at`.
pub fn subway(mesh: &mut MeshData, at: Vec3, right: Vec3, height: f32) {
    let line = Line { slant: 0.24, depth: 0.2 * height, ..Line::facing(at - right * 2.4 * height, right, height) };
    let half = spell(mesh, &SUBWAY, "SUB", line, 0.03, [WHITE_FACE, EDGE]);
    spell(mesh, &SUBWAY, "WAY", Line { at: line.at + right * (half + 0.03 * height), ..line }, 0.0, [YELLOW_FACE, EDGE]);
    // a black edge shows all round each of them
    let back = Line { at: line.at - Vec3::Y * 0.035 * height + right * 0.02 * height, depth: 0.19 * height, ..line };
    for (text, from) in [("SUB", 0.0), ("WAY", half + 0.03 * height)] {
        spell(mesh, &SUBWAY, text, Line { at: back.at + right * from, height: height * 1.07, ..back }, 0.03 * (text == "SUB") as u32 as f32 - 0.05, [EDGE; 2]);
    }
}

/// A line of the Crown Centre's own capitals, `gap` of their height apart, its middle at `at`.
pub fn crown(mesh: &mut MeshData, text: &str, at: Vec3, right: Vec3, height: f32, gap: f32, stuff: Material) {
    let wide: f32 = text.chars().map(|c| cut(&CROWN, c).1 + gap).sum::<f32>() - gap;
    let line = Line { depth: 0.012, ..Line::facing(at - right * 0.5 * wide * height, right, height) };
    spell(mesh, &CROWN, text, line, gap, [stuff; 2]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cut_letter_is_filled_all_over() {
        for alphabet in [&TESCO[..], &SUBWAY, &CROWN] {
            for (c, ..) in alphabet {
                for outline in cut(alphabet, *c).0 {
                    let flat: Vec<(f32, f32)> = outline.iter().map(|p| (p.x, p.y)).collect();
                    let whole = 0.5 * (0..outline.len()).map(|k| outline[k].perp_dot(outline[(k + 1) % outline.len()])).sum::<f32>().abs();
                    let filled: f32 = super::super::scene::triangulate(&flat).iter().map(|&[a, b, c]| 0.5 * (outline[b] - outline[a]).perp_dot(outline[c] - outline[a]).abs()).sum();
                    assert!((filled - whole).abs() < 0.02 * whole, "{c} is {whole} over all and {filled} of it's filled");
                }
            }
        }
    }

    #[test]
    fn the_name_is_as_wide_as_it_says() {
        let wide = |text: &str| text.chars().map(|c| cut(&TESCO, c).1).sum::<f32>();
        assert!((wide("TESCO") + wide("extra") - EXTRA_WIDE).abs() < 0.06, "{}", wide("TESCO") + wide("extra"));
    }
}
