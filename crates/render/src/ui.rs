//! Flat panels and text drawn over the finished picture, in pixels from the top left.

use bytemuck::{Pod, Zeroable};
use crate::lettering::{advance, letter, Letter};
use crate::print::Print;
use glam::{Vec2, Vec3, Vec4};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::OnceLock;

/// A filled rectangle, a line, or a letter.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct UiQuad {
    /// Left, top, width and height.
    pub rect: [f32; 4],
    pub color: [f32; 4],
    /// A letter's cell (see `letter_prints`) and `LETTER`, or anything else.
    pub cells: [u32; 2],
    /// Which way it runs, if it's a line: from the middle of its left end, `rect`'s width long and height thick. A letter's height, px,
    /// if it's that.
    pub along: [f32; 2],
}

impl UiQuad {
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Uint32x2, 3 => Float32x2];
}

/// What to draw over the next frame.
#[derive(Default)]
pub struct Ui {
    pub quads: Vec<UiQuad>,
}

impl Ui {
    pub fn rect(&mut self, at: Vec2, size: Vec2, color: Vec4) {
        self.quads.push(UiQuad { rect: [at.x, at.y, size.x, size.y], color: color.to_array(), cells: [u32::MAX; 2], along: [0.0; 2] });
    }

    /// A line `thick` px across. One with no length is a dot.
    pub fn line(&mut self, from: Vec2, to: Vec2, thick: f32, color: Vec4) {
        let along = (to - from).normalize_or(Vec2::X);
        let start = from - along * thick * 0.35;
        let long = from.distance(to) + thick * 0.7;
        self.quads.push(UiQuad { rect: [start.x, start.y, long, thick], color: color.to_array(), cells: [u32::MAX; 2], along: along.to_array() });
    }

    /// Writes `text` with letters `height` px tall, and returns how wide it came out.
    pub fn text(&mut self, at: Vec2, height: f32, color: Vec4, text: &str) -> f32 {
        // capitals come nine tenths of the way up, so there's room for them and for tails between lines set `height` apart
        let tall = height * 0.9;
        let mut x = at.x;
        for c in text.chars() {
            let (slot, width) = slot(c);
            if let Some(slot) = slot {
                let corner = Vec2::new(x - EDGE * tall, at.y + height * 0.95 - (1.0 + EDGE) * tall);
                self.quads.push(UiQuad { rect: [corner.x, corner.y, CELL.x * tall, CELL.y * tall], color: color.to_array(), cells: [slot, LETTER], along: [tall, 0.0] });
            }
            x += width * tall;
        }
        x - at.x
    }

    /// How wide `text` comes out `height` px tall.
    pub fn text_width(height: f32, text: &str) -> f32 {
        text.chars().map(|c| slot(c).1).sum::<f32>() * height * 0.9
    }
}

/// Marks a quad as a letter; the shader has the same.
const LETTER: u32 = 0x1e77e4;
/// The letters' strokes are kept as distances from the pen, in cells this many across and down a print.
const ACROSS: usize = 8;
const DOWN: usize = 5;
/// How big a cell is in letter heights, and how much of that is margin to the left of a letter and over its top.
const CELL: Vec2 = Vec2::new(1.25, 1.55);
const EDGE: f32 = 0.12;
/// The furthest from the pen that's told apart, letter heights, half either side of the pen's own edge.
const REACH: f32 = 0.36;
/// How wide the pen is, letter heights.
const PEN: f32 = 0.15;

/// Let out this much more than print is, since letters this small run together, letter heights.
const LOOSE: f32 = 0.05;

/// The letters the screen has, in the order of their cells.
const SHOWN: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789&%£+-=.,:!?'\"/()[]>|°";

/// Which cell a letter's in, none for a space, and how far on the next one starts.
fn slot(c: char) -> (Option<u32>, f32) {
    static KNOWN: OnceLock<HashMap<char, (Option<u32>, f32)>> = OnceLock::new();
    let known = KNOWN.get_or_init(|| {
        let letters = SHOWN.chars().enumerate().map(|(k, c)| (c, (Some(k as u32), advance(&shown(c)) + LOOSE)));
        letters.chain([(' ', (None, advance(&letter(' '))))]).collect()
    });
    *known.get(&c).or_else(|| known.get(&c.to_ascii_uppercase())).unwrap_or(&known[&' '])
}

/// The degree sign is only ever wanted here.
fn shown(c: char) -> Letter {
    if c != '°' {
        return letter(c);
    }
    let round = |k: usize| Vec2::new(0.12, 0.86) + 0.12 * Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0);
    Letter { lengths: (0..12).map(|k| [round(k), round(k + 1)]).collect(), width: 0.24 }
}

/// The prints the letters are drawn from: the first the renderer has.
pub(crate) fn letter_prints() -> Vec<Print> {
    let letters: Vec<Letter> = SHOWN.chars().map(shown).collect();
    letters
        .par_chunks(ACROSS * DOWN)
        .map(|page| {
            let mut print = Print::clear();
            for (k, letter) in page.iter().enumerate() {
                let place = Vec2::new((k % ACROSS) as f32, (k / ACROSS) as f32);
                let grid = Vec2::new(ACROSS as f32, DOWN as f32);
                print.paint(place / grid, (place + 1.0) / grid, Vec3::ONE, |p| {
                    let at = (p * grid - place) * CELL;
                    let on = Vec2::new(at.x - EDGE, 1.0 + EDGE - at.y);
                    0.5 - (letter.distance(on) - PEN * 0.5) / REACH
                });
            }
            print
        })
        .collect()
}
