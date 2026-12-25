//! Lettering in different hands, for the names over the shops: `glengine::render::lettering`'s strokes drawn thick and thin, with
//! feet on them, leaning or close together.

use super::works::Sketch;
use glengine::glam::Vec2;
use glengine::render::lettering::{advance, letter, Letter};
use glengine::render::Material;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Light,
    Sans,
    Bold,
    /// Very heavy, and close.
    Slab,
    Serif,
    /// Leaning, thick and thin.
    Script,
    /// Narrow capitals.
    Tall,
}

/// `lettering`'s letter, or one of those it hasn't got.
fn drawn(c: char) -> Letter {
    if c != '#' {
        return letter(c);
    }
    let line = |a: (f32, f32), b: (f32, f32)| [Vec2::from(a), Vec2::from(b)];
    Letter { lengths: vec![line((0.1, 0.0), (0.22, 1.0)), line((0.38, 0.0), (0.5, 1.0)), line((0.0, 0.32), (0.56, 0.32)), line((0.04, 0.68), (0.6, 0.68))], width: 0.6 }
}

/// A letter's lines with the middle taken out of any two that are near enough one: its curves are cut finely enough for a sign to
/// be read from across the road, which small print and the insides of shops don't want.
fn thinned(lengths: &[[Vec2; 2]], slack: f32) -> Vec<[Vec2; 2]> {
    let mut out: Vec<[Vec2; 2]> = Vec::with_capacity(lengths.len());
    // what's been left out since the last one that was kept
    let mut skipped: Vec<Vec2> = Vec::new();
    for &[a, b] in lengths {
        if let Some(last) = out.last_mut() {
            let way = (b - last[0]).normalize_or_zero();
            let off = |p: &Vec2| (*p - last[0]).perp_dot(way).abs();
            if last[1].distance(a) < 0.001 && way != Vec2::ZERO && (a - last[0]).dot(b - a) > 0.0 && off(&a) < slack && skipped.iter().all(|p| off(p) < slack) {
                skipped.push(a);
                last[1] = b;
                continue;
            }
        }
        skipped.clear();
        out.push([a, b]);
    }
    out
}

struct Pen {
    /// How wide an upright stroke is and a level one, as shares of the height.
    thick: f32,
    thin: f32,
    feet: f32,
    slant: f32,
    /// How wide a letter is beside how it's drawn, and how much closer they stand.
    stretch: f32,
    close: f32,
}

impl Hand {
    fn pen(self) -> Pen {
        let plain = |thick: f32, stretch: f32, close: f32| Pen { thick, thin: thick * 0.92, feet: 0.0, slant: 0.0, stretch, close };
        match self {
            Hand::Light => plain(0.085, 1.0, 0.0),
            Hand::Sans => plain(0.135, 1.0, 0.02),
            Hand::Bold => plain(0.2, 1.06, 0.0),
            Hand::Slab => plain(0.27, 1.12, -0.03),
            Hand::Serif => Pen { thick: 0.145, thin: 0.06, feet: 0.12, slant: 0.0, stretch: 1.02, close: -0.03 },
            Hand::Script => Pen { thick: 0.13, thin: 0.06, feet: 0.0, slant: 0.3, stretch: 0.95, close: 0.09 },
            Hand::Tall => plain(0.15, 0.68, 0.05),
        }
    }
}

fn step(glyph: &Letter, pen: &Pen) -> f32 {
    advance(glyph) * pen.stretch + if glyph.lengths.is_empty() { 0.0 } else { pen.thick * 0.5 - pen.close }
}

/// How wide `text` comes out, `tall` high.
pub fn width(text: &str, tall: f32, hand: Hand) -> f32 {
    let pen = hand.pen();
    (text.chars().map(|c| step(&drawn(c), &pen)).sum::<f32>() - 0.2).max(0.0) * tall
}

/// Writes `text` from (u, v, w), the left end of the line it stands on, raised `thick` off what it's on or painted flat if that's
/// nothing. Gives how wide it came out.
pub fn write(s: &mut Sketch, text: &str, (u, v, w): (f32, f32, f32), tall: f32, hand: Hand, material: Material, thick: f32) -> f32 {
    let pen = hand.pen();
    let slack = if tall < 0.1 { 0.05 } else if tall < 0.18 { 0.02 } else { 0.004 };
    let mut from = 0.5 * pen.thick;
    for c in text.chars() {
        let glyph = drawn(c);
        let lengths = thinned(&glyph.lengths, slack);
        let at = |p: Vec2| Vec2::new(u + (from + p.x * pen.stretch + pen.slant * p.y) * tall, v + p.y * tall);
        for (k, &[a, b]) in lengths.iter().enumerate() {
            let way = (b - a).normalize_or(Vec2::Y);
            let half = 0.5 * tall * (pen.thin + (pen.thick - pen.thin) * way.y.abs());
            stroke(s, at(a), at(b), half, w, tall, material, thick);
            if pen.feet > 0.0 && way.y.abs() > 0.8 {
                // an end that no other stroke starts from gets a foot
                for end in [a, b] {
                    let met = lengths.iter().enumerate().any(|(j, other)| j != k && other.iter().any(|p| p.distance(end) < 0.02));
                    if !met || end.y < 0.02 || end.y > 0.98 {
                        let reach = Vec2::X * pen.feet;
                        stroke(s, at(end - reach), at(end + reach), 0.5 * tall * pen.thin, w, 0.0, material, thick);
                    }
                }
            }
        }
        from += step(&glyph, &pen);
    }
    (from - 0.2) * tall
}

#[allow(clippy::too_many_arguments)]
fn stroke(s: &mut Sketch, a: Vec2, b: Vec2, half: f32, w: f32, tall: f32, material: Material, thick: f32) {
    let way = (b - a).normalize_or_zero();
    if way == Vec2::ZERO {
        // a dot
        let (a, b) = (a - Vec2::splat(half), a + Vec2::splat(half));
        s.front([a.x, b.x], [a.y, b.y], w + thick, material);
        return;
    }
    // each runs on a little into the next, so there's no notch where they meet at a corner
    let on = way * half * if tall > 0.0 { 0.75 } else { 0.0 };
    let (a, b, side) = (a - on, b + on, way.perp() * half);
    let round = [a - side, b - side, b + side, a + side];
    s.face(&round.map(|p| [p.x, p.y, w + thick]), material);
    if thick > 0.03 {
        for k in 0..4 {
            let (p, q) = (round[k], round[(k + 1) % 4]);
            s.face(&[[p.x, p.y, w], [q.x, q.y, w], [q.x, q.y, w + thick], [p.x, p.y, w + thick]], material);
        }
    }
}

/// Writes `text` in the middle of `u`, no more than `tall` and made smaller to fit.
#[allow(clippy::too_many_arguments)]
pub fn centred(s: &mut Sketch, text: &str, u: [f32; 2], (v, w): (f32, f32), tall: f32, hand: Hand, material: Material, thick: f32) {
    let long = width(text, 1.0, hand).max(0.01);
    let tall = tall.min(0.94 * (u[1] - u[0]) / long);
    write(s, text, (0.5 * (u[0] + u[1] - long * tall), v, w), tall, hand, material, thick);
}
