//! Letters as strokes of a round pen, so they can be drawn at any size and weight: on prints, signs and the screen.

use glam::Vec2;

/// Each letter's strokes, in a box one high from the line it stands on: `l` runs straight from point to point, `s` curves
/// smoothly through them, and `o` curves round to where it began. After the letter comes how wide it is.
#[rustfmt::skip]
const LETTERS: [(char, f32, &str); 82] = [
    ('A', 0.70, "l 0 0 .35 1 .7 0;l .12 .32 .58 .32"),
    ('B', 0.60, "l 0 0 0 1 .3 1;s .3 1 .5 .95 .56 .77 .5 .58 .3 .53;l .3 .53 0 .53;s .3 .53 .54 .47 .6 .27 .54 .07 .3 0;l .3 0 0 0"),
    ('C', 0.68, "s .66 .82 .5 .97 .3 .99 .1 .85 0 .5 .1 .15 .3 .01 .5 .03 .66 .18"),
    ('D', 0.66, "l .25 0 0 0 0 1 .25 1;s .25 1 .48 .93 .62 .74 .66 .5 .62 .26 .48 .07 .25 0"),
    ('E', 0.54, "l .54 1 0 1 0 0 .54 0;l 0 .52 .46 .52"),
    ('F', 0.52, "l .52 1 0 1 0 0;l 0 .5 .45 .5"),
    ('G', 0.72, "s .67 .82 .5 .97 .3 .99 .1 .85 0 .5 .1 .15 .3 .01 .52 .03 .7 .16;l .7 .16 .7 .45 .42 .45"),
    ('H', 0.64, "l 0 0 0 1;l .64 0 .64 1;l 0 .52 .64 .52"),
    ('I', 0.00, "l 0 0 0 1"),
    ('J', 0.42, "l .42 1 .42 .25;s .42 .25 .38 .07 .22 0 .06 .07 0 .22"),
    ('K', 0.60, "l 0 0 0 1;l .58 1 0 .4;l .2 .6 .6 0"),
    ('L', 0.50, "l 0 1 0 0 .5 0"),
    ('M', 0.80, "l 0 0 0 1 .4 .3 .8 1 .8 0"),
    ('N', 0.66, "l 0 0 0 1 .66 0 .66 1"),
    ('O', 0.76, "o .38 1 .11 .86 0 .5 .11 .14 .38 0 .65 .14 .76 .5 .65 .86"),
    ('P', 0.56, "l 0 0 0 1 .28 1;s .28 1 .5 .94 .56 .73 .5 .52 .28 .46;l .28 .46 0 .46"),
    ('Q', 0.76, "o .38 1 .11 .86 0 .5 .11 .14 .38 0 .65 .14 .76 .5 .65 .86;l .5 .24 .76 -.04"),
    ('R', 0.60, "l 0 0 0 1 .3 1;s .3 1 .52 .94 .58 .74 .52 .54 .3 .48;l .3 .48 0 .48;l .3 .48 .6 0"),
    ('S', 0.56, "s .52 .84 .42 .96 .27 1 .1 .94 .03 .77 .1 .6 .28 .52 .47 .43 .56 .25 .47 .06 .28 0 .11 .04 0 .18"),
    ('T', 0.60, "l 0 1 .6 1;l .3 1 .3 0"),
    ('U', 0.64, "l 0 1 0 .32;s 0 .32 .07 .08 .32 0 .57 .08 .64 .32;l .64 .32 .64 1"),
    ('V', 0.66, "l 0 1 .33 0 .66 1"),
    ('W', 0.96, "l 0 1 .24 0 .48 .8 .72 0 .96 1"),
    ('X', 0.62, "l 0 0 .62 1;l 0 1 .62 0"),
    ('Y', 0.62, "l 0 1 .31 .48 .62 1;l .31 .48 .31 0"),
    ('Z', 0.58, "l 0 1 .58 1 0 0 .58 0"),
    ('a', 0.48, "l .48 .68 .48 0;o .24 .7 .06 .6 0 .35 .06 .1 .24 0 .42 .1 .48 .35 .42 .6"),
    ('b', 0.50, "l 0 1 0 0;o .26 .7 .07 .6 0 .35 .07 .1 .26 0 .44 .1 .5 .35 .44 .6"),
    ('c', 0.46, "s .45 .56 .36 .67 .22 .7 .06 .59 0 .35 .06 .11 .22 0 .36 .03 .45 .14"),
    ('d', 0.50, "l .5 1 .5 0;o .24 .7 .06 .6 0 .35 .06 .1 .24 0 .43 .1 .5 .35 .43 .6"),
    ('e', 0.48, "l .01 .37 .48 .37;s .48 .37 .42 .61 .25 .7 .07 .6 0 .35 .07 .1 .25 0 .4 .04 .47 .15"),
    ('f', 0.32, "s .32 .98 .2 1 .12 .93 .11 .8;l .11 .8 .11 0;l 0 .67 .28 .67"),
    ('g', 0.48, "l .48 .68 .48 -.06;s .48 -.06 .42 -.24 .24 -.3 .04 -.22;o .24 .7 .06 .6 0 .35 .06 .1 .24 0 .42 .1 .48 .35 .42 .6"),
    ('h', 0.46, "l 0 1 0 0;s 0 .45 .08 .63 .25 .7 .41 .63 .46 .45;l .46 .45 .46 0"),
    ('i', 0.00, "l 0 .68 0 0;l 0 .94 0 .96"),
    ('j', 0.14, "l .14 .68 .14 -.12;s .14 -.12 .1 -.26 0 -.29;l .14 .94 .14 .96"),
    ('k', 0.46, "l 0 1 0 0;l .43 .68 0 .27;l .15 .42 .46 0"),
    ('l', 0.00, "l 0 1 0 0"),
    ('m', 0.76, "l 0 .68 0 0;s 0 .45 .07 .64 .2 .7 .33 .64 .38 .47;l .38 .47 .38 0;s .38 .45 .45 .64 .58 .7 .71 .64 .76 .47;l .76 .47 .76 0"),
    ('n', 0.46, "l 0 .68 0 0;s 0 .45 .08 .63 .25 .7 .41 .63 .46 .45;l .46 .45 .46 0"),
    ('o', 0.50, "o .25 .7 .07 .6 0 .35 .07 .1 .25 0 .43 .1 .5 .35 .43 .6"),
    ('p', 0.50, "l 0 .68 0 -.3;o .26 .7 .07 .6 0 .35 .07 .1 .26 0 .44 .1 .5 .35 .44 .6"),
    ('q', 0.50, "l .5 .68 .5 -.3;o .24 .7 .06 .6 0 .35 .06 .1 .24 0 .43 .1 .5 .35 .43 .6"),
    ('r', 0.30, "l 0 .68 0 0;s 0 .42 .06 .6 .17 .69 .3 .69"),
    ('s', 0.42, "s .39 .59 .3 .68 .19 .7 .07 .65 .03 .53 .09 .42 .22 .36 .36 .3 .42 .18 .35 .05 .21 0 .09 .02 0 .13"),
    ('t', 0.32, "l .11 .92 .11 .18;s .11 .18 .13 .05 .22 0 .32 .02;l 0 .67 .3 .67"),
    ('u', 0.46, "l 0 .68 0 .25;s 0 .25 .05 .07 .21 0 .38 .07 .46 .25;l .46 .68 .46 0"),
    ('v', 0.46, "l 0 .68 .23 0 .46 .68"),
    ('w', 0.70, "l 0 .68 .18 0 .35 .56 .52 0 .7 .68"),
    ('x', 0.44, "l 0 0 .44 .68;l 0 .68 .44 0"),
    ('y', 0.46, "l 0 .68 .24 0;s .46 .68 .24 0 .14 -.23 0 -.29"),
    ('z', 0.42, "l 0 .68 .42 .68 0 0 .42 0"),
    ('0', 0.56, "o .28 1 .08 .87 0 .5 .08 .13 .28 0 .48 .13 .56 .5 .48 .87"),
    ('1', 0.24, "l 0 .8 .24 1 .24 0"),
    ('2', 0.54, "s .02 .76 .09 .93 .27 1 .45 .93 .52 .74 .44 .53;l .44 .53 0 0 .54 0"),
    ('3', 0.54, "s .03 .85 .14 .97 .28 1 .44 .94 .5 .76 .42 .59 .22 .53;s .22 .53 .46 .48 .54 .27 .46 .06 .26 0 .1 .04 0 .17"),
    ('4', 0.58, "l .42 0 .42 1 0 .3 .58 .3"),
    ('5', 0.54, "l .49 1 .1 1 .05 .55;s .05 .55 .27 .63 .47 .54 .54 .32 .46 .09 .25 0 .09 .04 0 .16"),
    ('6', 0.56, "s .48 .92 .34 1 .16 .93 .04 .7 0 .36 .07 .1 .28 0 .49 .1 .56 .31 .49 .53 .29 .62 .1 .54 .01 .36"),
    ('7', 0.52, "l 0 1 .52 1 .16 0"),
    ('8', 0.56, "o .28 .54 .1 .62 .04 .77 .1 .93 .28 1 .46 .93 .52 .77 .46 .62;o .28 .54 .07 .45 0 .27 .07 .08 .28 0 .49 .08 .56 .27 .49 .45"),
    ('9', 0.56, "s .08 .08 .22 0 .4 .07 .52 .3 .56 .64 .49 .9 .28 1 .07 .9 0 .69 .07 .47 .27 .38 .46 .46 .55 .64"),
    ('&', 0.72, "s .7 0 .5 .24 .22 .62 .16 .8 .22 .95 .34 1 .46 .94 .5 .8 .42 .66 .2 .5 .05 .36 0 .22 .07 .05 .25 0 .44 .06 .6 .24 .67 .46"),
    ('%', 0.76, "l .12 0 .64 1;o .15 1 .03 .9 0 .77 .03 .64 .15 .54 .27 .64 .3 .77 .27 .9;o .61 .46 .49 .36 .46 .23 .49 .1 .61 0 .73 .1 .76 .23 .73 .36"),
    ('£', 0.56, "s .52 .86 .42 .98 .28 1 .16 .9 .14 .72 .18 .5 .16 .22 0 0;l 0 0 .56 0;l 0 .48 .42 .48"),
    ('+', 0.50, "l .25 .25 .25 .75;l 0 .5 .5 .5"),
    ('-', 0.32, "l 0 .42 .32 .42"),
    ('=', 0.46, "l 0 .58 .46 .58;l 0 .32 .46 .32"),
    ('.', 0.00, "l 0 .01 0 .02"),
    (',', 0.06, "l .06 .02 0 -.16"),
    (':', 0.00, "l 0 .06 0 .07;l 0 .55 0 .56"),
    ('!', 0.00, "l 0 1 0 .3;l 0 .01 0 .02"),
    ('?', 0.44, "s 0 .78 .07 .94 .22 1 .38 .94 .44 .77 .37 .6 .24 .48 .21 .3;l .21 .01 .21 .02"),
    ('\'', 0.00, "l 0 1 0 .8"),
    ('"', 0.18, "l 0 1 0 .8;l .18 1 .18 .8"),
    ('/', 0.40, "l 0 -.1 .4 1.05"),
    ('(', 0.20, "s .2 1.08 .05 .82 0 .5 .05 .14 .2 -.12"),
    (')', 0.20, "s 0 1.08 .15 .82 .2 .5 .15 .14 0 -.12"),
    ('[', 0.18, "l .18 1.05 0 1.05 0 -.1 .18 -.1"),
    (']', 0.18, "l 0 1.05 .18 1.05 .18 -.1 0 -.1"),
    ('>', 0.44, "l 0 .8 .44 .45 0 .1"),
    ('|', 0.00, "l 0 1.05 0 -.15"),
];

/// Gap between letters and the width of a space, in letter heights.
const GAP: f32 = 0.2;
const SPACE: f32 = 0.34;

/// A letter ready to draw: its strokes as straight lengths, and how wide it is.
#[derive(Clone, Debug, Default)]
pub struct Letter {
    pub lengths: Vec<[Vec2; 2]>,
    pub width: f32,
}

impl Letter {
    /// How far a point is from the pen's path.
    pub fn distance(&self, p: Vec2) -> f32 {
        let squared = self.lengths.iter().fold(f32::MAX, |near, &[a, b]| {
            let along = b - a;
            let t = ((p - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
            near.min(p.distance_squared(a + along * t))
        });
        squared.sqrt()
    }
}

/// The strokes of `c`, or of its capital if only that's drawn; nothing for a space or anything not known.
pub fn letter(c: char) -> Letter {
    let find = |c: char| LETTERS.iter().find(|l| l.0 == c);
    let Some((_, width, strokes)) = find(c).or_else(|| find(c.to_ascii_uppercase())) else {
        return Letter { lengths: Vec::new(), width: SPACE };
    };
    let mut lengths = Vec::new();
    for stroke in strokes.split(';') {
        let mut words = stroke.split_ascii_whitespace();
        let kind = words.next().unwrap_or("l");
        let numbers: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
        let points: Vec<Vec2> = numbers.as_chunks::<2>().0.iter().map(|&p| Vec2::from(p)).collect();
        if kind == "l" {
            lengths.extend(points.windows(2).map(|w| [w[0], w[1]]));
            continue;
        }
        // through every point, leaving each the way its neighbours lie (Catmull and Rom)
        let (n, round) = (points.len() as i32, kind == "o");
        let at = |k: i32| points[if round { k.rem_euclid(n) } else { k.clamp(0, n - 1) } as usize];
        for k in 0..if round { n } else { n - 1 } {
            let [a, b, c, d] = [at(k - 1), at(k), at(k + 1), at(k + 2)];
            let on = |t: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * (b - c) + d - a) * t * t * t);
            const PARTS: usize = 5;
            lengths.extend((0..PARTS).map(|i| [on(i as f32 / PARTS as f32), on((i + 1) as f32 / PARTS as f32)]));
        }
    }
    Letter { lengths, width: *width }
}

/// How far on the next letter starts, for letters one high.
pub fn advance(letter: &Letter) -> f32 {
    letter.width + if letter.lengths.is_empty() { 0.0 } else { GAP }
}

/// How long `text` comes out, with letters one high.
pub fn text_width(text: &str) -> f32 {
    (text.chars().map(|c| advance(&letter(c))).sum::<f32>() - GAP).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_strokes_inside_its_own_box() {
        for (c, width, _) in LETTERS {
            let letter = letter(c);
            assert!(!letter.lengths.is_empty(), "{c} has no strokes");
            for p in letter.lengths.iter().flatten() {
                assert!(p.x > -0.05 && p.x < width + 0.05 && p.y > -0.35 && p.y < 1.12, "{c} goes to {p} in a box {width} wide");
            }
        }
    }

    #[test]
    fn small_letters_that_are_not_drawn_would_fall_back_on_capitals_and_a_space_is_just_a_gap() {
        assert!(letter(' ').lengths.is_empty());
        assert!(letter('e').lengths.len() != letter('E').lengths.len());
        assert!((text_width("II") - GAP).abs() < 1e-6);
    }
}
