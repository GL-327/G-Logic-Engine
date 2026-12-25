//! Windows over the shops: sashes set back in their walls, wide modern ones, round-headed ones, and the bays, bows and oriels that
//! stand out over the pavement. Nobody's seen upstairs, so the glass is dark with a blind or a curtain behind some of it.

use super::scene::Frame;
use super::works::{askew, paint, Facing, Paint, Sketch, Works};
use crate::shop::stuff;
use glengine::glam::Vec3;
use glengine::render::{Material, Surface};

/// How far back from the wall's face a window's set.
pub const BACK: f32 = 0.11;

#[derive(Clone, Copy, Debug)]
pub enum Glazing {
    /// Two sliding halves, each this many panes across and up.
    Sash(usize, usize),
    /// Lights side by side, and how much of its height a row of small ones along the top takes.
    Lights(usize, f32),
    /// Lights side by side of small panes, each this many across and up.
    Small(usize, usize, usize),
}

/// What's over a window, and what colour.
#[derive(Clone, Copy, Debug)]
pub enum Head {
    Plain,
    /// Bricks on end.
    Bricks(u32),
    Lintel(u32),
    /// Stones fanned out over it, and with a keystone.
    Splayed(u32),
    Keyed(u32),
    /// A moulding all round, and with a ledge on brackets over it.
    Moulded(u32),
    Hood(u32),
    Pediment(u32),
    /// Its top's a half circle, with a ring of this round it.
    Round(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// How wide and how tall its opening is.
    pub size: (f32, f32),
    pub glazing: Glazing,
    pub joinery: u32,
    pub head: Head,
    /// The colour of its sill, or none.
    pub sill: Option<u32>,
}

/// How a bay stands out, seen from over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    Square,
    Canted,
    Bow,
}

/// Something with windows round it that stands out from a wall.
#[derive(Clone, Copy, Debug)]
pub struct Bay {
    pub plan: Plan,
    pub wide: f32,
    pub deep: f32,
    /// How far up from its foot it goes, and each storey's sill and head in that.
    pub tall: f32,
    pub storeys: &'static [(f32, f32)],
    pub glazing: Glazing,
    pub joinery: u32,
    /// What's between and under its windows.
    pub panels: Facing,
    /// The lead or tiles over it, and how high they go up the wall.
    pub roof: (u32, f32),
}

/// A number from 0 to 1 that's always the same for the same place.
pub fn chance(at: Vec3, salt: f32) -> f32 {
    ((at.x * 12.9898 + at.y * 37.719 + at.z * 78.233 + salt * 11.17).sin() * 43758.547).fract().abs()
}

const DARK: Material = Material::new(Vec3::new(0.018, 0.022, 0.027), 0.05, 0.0, Surface::Plain);

/// Glass with an unlit room behind it.
pub fn dark_glass(sketch: &mut Sketch, u: [f32; 2], v: [f32; 2], w: f32) {
    let place = sketch.frame.at(u[0], v[0], w);
    let behind = |shade: f32| Material { color: Vec3::new(0.3, 0.28, 0.25) * shade, ..DARK };
    let (wide, tall) = (u[1] - u[0], v[1] - v[0]);
    match (chance(place, 1.0) * 10.0) as u32 {
        // a blind part of the way down
        0..=2 => {
            let to = v[1] - tall * (0.25 + 0.5 * chance(place, 2.0));
            sketch.front(u, [to, v[1]], w, behind(0.55));
            sketch.front(u, [v[0], to], w, DARK);
        }
        // curtains drawn back
        3..=5 => {
            let hung = wide * (0.12 + 0.1 * chance(place, 3.0));
            sketch.front([u[0], u[0] + hung], v, w, behind(0.4));
            sketch.front([u[0] + hung, u[1] - hung], v, w, DARK);
            sketch.front([u[1] - hung, u[1]], v, w, behind(0.4));
        }
        6 => sketch.front(u, v, w, behind(0.3)),
        _ => sketch.front(u, v, w, DARK),
    }
}

/// A window's frame, bars and glass filling `u` by `v`, the glass `w` out.
pub fn glazing(sketch: &mut Sketch, u: [f32; 2], v: [f32; 2], w: f32, glazing: Glazing, joinery: Paint) {
    let wood = joinery.material();
    let bar = |sketch: &mut Sketch, u: [f32; 2], v: [f32; 2], proud: f32| sketch.front(u, v, w + proud, wood);
    let around = |sketch: &mut Sketch, u: [f32; 2], v: [f32; 2], by: f32, proud: f32| {
        bar(sketch, [u[0], u[0] + by], v, proud);
        bar(sketch, [u[1] - by, u[1]], v, proud);
        bar(sketch, [u[0] + by, u[1] - by], [v[0], v[0] + by * 1.3], proud);
        bar(sketch, [u[0] + by, u[1] - by], [v[1] - by, v[1]], proud);
    };
    let panes = |sketch: &mut Sketch, u: [f32; 2], v: [f32; 2], across: usize, up: usize, proud: f32| {
        for k in 1..across {
            let at = u[0] + (u[1] - u[0]) * k as f32 / across as f32;
            bar(sketch, [at - 0.012, at + 0.012], v, proud);
        }
        for k in 1..up {
            let at = v[0] + (v[1] - v[0]) * k as f32 / up as f32;
            bar(sketch, u, [at - 0.012, at + 0.012], proud);
        }
    };
    dark_glass(sketch, u, v, w);
    match glazing {
        Glazing::Sash(across, up) => {
            // the top half slides in front of the bottom one
            let half = 0.5 * (v[0] + v[1]);
            around(sketch, u, v, 0.05, 0.035);
            let inner = [u[0] + 0.05, u[1] - 0.05];
            around(sketch, inner, [half - 0.02, v[1] - 0.05], 0.045, 0.022);
            around(sketch, inner, [v[0] + 0.06, half + 0.02], 0.045, 0.01);
            panes(sketch, inner, [half, v[1] - 0.05], across, up, 0.018);
            panes(sketch, inner, [v[0] + 0.06, half], across, up, 0.007);
        }
        Glazing::Lights(lights, top) => {
            around(sketch, u, v, 0.06, 0.035);
            for k in 1..lights {
                let at = u[0] + (u[1] - u[0]) * k as f32 / lights as f32;
                bar(sketch, [at - 0.035, at + 0.035], v, 0.03);
            }
            if top > 0.0 {
                let at = v[1] - (v[1] - v[0]) * top;
                bar(sketch, u, [at - 0.03, at + 0.03], 0.03);
            }
        }
        Glazing::Small(lights, across, up) => {
            around(sketch, u, v, 0.05, 0.035);
            for k in 0..lights {
                let part = [u[0] + (u[1] - u[0]) * k as f32 / lights as f32, u[0] + (u[1] - u[0]) * (k + 1) as f32 / lights as f32];
                if k > 0 {
                    bar(sketch, [part[0] - 0.03, part[0] + 0.03], v, 0.03);
                }
                panes(sketch, part, v, across, up, 0.012);
            }
        }
    }
}

/// Points round the top half of a circle, from its right end to its left.
pub fn arc(middle: f32, spring: f32, radius: f32, steps: usize) -> Vec<(f32, f32)> {
    (0..=steps)
        .map(|k| {
            let angle = std::f32::consts::PI * k as f32 / steps as f32;
            (middle + radius * angle.cos(), spring + radius * angle.sin())
        })
        .collect()
}

/// Fills the corners over a round head in a square opening with wall, and turns the arch's underside back to `w`.
pub fn spandrels(sketch: &mut Sketch, u: [f32; 2], top: f32, w: f32, wall: Material, reveal: Material) {
    let (middle, radius) = (0.5 * (u[0] + u[1]), 0.5 * (u[1] - u[0]));
    let round = arc(middle, top - radius, radius, 12);
    for pair in round.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        sketch.face(&[[a.0, a.1, 0.0], [a.0, top, 0.0], [b.0, top, 0.0], [b.0, b.1, 0.0]], wall);
        sketch.face(&[[b.0, b.1, w], [a.0, a.1, w], [a.0, a.1, 0.0], [b.0, b.1, 0.0]], reveal);
    }
}

/// A ring of dressed stones round an arch, `wide` across and standing out by `proud`.
pub fn ring(sketch: &mut Sketch, middle: f32, spring: f32, radius: f32, wide: f32, proud: f32, material: Material) {
    let (inner, outer) = (arc(middle, spring, radius, 12), arc(middle, spring, radius + wide, 12));
    for k in 0..12 {
        let (a, b, c, d) = (inner[k], outer[k], outer[k + 1], inner[k + 1]);
        sketch.face(&[[a.0, a.1, proud], [b.0, b.1, proud], [c.0, c.1, proud], [d.0, d.1, proud]], material);
        sketch.face(&[[b.0, b.1, proud], [b.0, b.1, 0.0], [c.0, c.1, 0.0], [c.0, c.1, proud]], material);
    }
}

/// Puts a window in the opening that's been left for it, whose sill is at `v` and middle at `u`.
pub fn window(works: &mut Works, frame: Frame, u: f32, v: f32, window: &Window, wall: Material) {
    let (wide, tall) = window.size;
    let (left, right, top) = (u - 0.5 * wide, u + 0.5 * wide, v + tall);
    let mut s = Sketch::new(frame);
    glazing(&mut s, [left, right], [v, top], -BACK, window.glazing, paint(window.joinery));
    s.side(left, [v, top], [-BACK, 0.0], true, wall);
    s.side(right, [v, top], [-BACK, 0.0], false, wall);
    let flat = !matches!(window.head, Head::Round(_));
    if flat {
        s.under([left, right], top, [-BACK, 0.0], wall);
    }
    if let Some(stone) = window.sill {
        let stone = Facing::Smooth(stone).material();
        s.boxed([left - 0.08, right + 0.08], [v - 0.09, v + 0.005], [-BACK, 0.07], stone);
    } else {
        s.top([left, right], v, [-BACK, 0.0], wall);
    }
    head(&mut s, window.head, [left, right], [v, top], wall);
    works.thing(frame, [left, right], [v, top], [-BACK - 0.08, -BACK + 0.03], s, stuff::SASH);
}

/// A window drawn on the face of a wall that has no opening for it: its frame stands out a finger's breadth, with a line of shade down
/// one side and along the top as there would be in a real one.
pub fn drawn(s: &mut Sketch, u: f32, v: f32, window: &Window, wall: Material) {
    let (wide, tall) = window.size;
    let (left, right, top) = (u - 0.5 * wide, u + 0.5 * wide, v + tall);
    let shade = Material { color: wall.color * 0.28, ..wall };
    s.front([left - 0.05, right], [v, top + 0.06], 0.006, shade);
    glazing(s, [left, right], [v, top], 0.012, window.glazing, paint(window.joinery));
    if let Some(stone) = window.sill {
        s.boxed([left - 0.08, right + 0.08], [v - 0.09, v + 0.005], [0.0, 0.07], Facing::Smooth(stone).material());
    }
    if !matches!(window.head, Head::Round(_)) {
        head(s, window.head, [left, right], [v, top], wall);
    }
}

/// A panelled door with a light over it, shut, in the opening that's been left for it.
#[allow(clippy::too_many_arguments)]
pub fn door(works: &mut Works, frame: Frame, u: f32, v: f32, (wide, tall): (f32, f32), color: u32, over: Head, wall: Material) {
    let (left, right, top) = (u - 0.5 * wide, u + 0.5 * wide, v + tall);
    let wood = Material { roughness: 0.35, ..paint(color).material() };
    let white = paint(0xe9e7df).material();
    let mut s = Sketch::new(frame);
    let back = -0.18;
    let leaf = v + (tall - 0.45).max(1.95).min(tall);
    s.front([left, right], [v, top], back, white);
    let leaves = if wide > 1.35 { 2 } else { 1 };
    for k in 0..leaves {
        let (a, b) = (left + 0.07 + (wide - 0.14) * k as f32 / leaves as f32, left + 0.07 + (wide - 0.14) * (k + 1) as f32 / leaves as f32 - 0.01);
        s.boxed([a, b], [v + 0.02, leaf - 0.04], [back, back + 0.04], wood);
        for (low, high) in [(0.08, 0.42), (0.5, 0.92)] {
            for (l, r) in [(0.12, 0.46), (0.54, 0.88)] {
                let height = leaf - 0.06 - v;
                s.boxed([a + (b - a) * l, a + (b - a) * r], [v + height * low, v + height * high], [back + 0.04, back + 0.05], wood);
            }
        }
        let knob = if k == 0 { b - 0.09 } else { a + 0.05 };
        s.boxed([knob, knob + 0.04], [v + 1.0, v + 1.04], [back + 0.04, back + 0.1], Material::new(Vec3::new(0.6, 0.45, 0.15), 0.3, 1.0, Surface::Metal));
    }
    if top - leaf > 0.2 {
        dark_glass(&mut s, [left + 0.08, right - 0.08], [leaf + 0.03, top - 0.05], back + 0.012);
    }
    s.side(left, [v, top], [back, 0.0], true, wall);
    s.side(right, [v, top], [back, 0.0], false, wall);
    s.under([left, right], top, [back, 0.0], wall);
    s.boxed([left - 0.05, right + 0.05], [v - 0.16, v], [back, 0.12], Facing::Smooth(0x9a9488).material());
    head(&mut s, over, [left, right], [v, top], wall);
    works.thing(frame, [left, right], [v, top], [back - 0.07, back + 0.04], s, stuff::TIMBER);
}

fn head(s: &mut Sketch, head: Head, [left, right]: [f32; 2], [v, top]: [f32; 2], wall: Material) {
    let smooth = |hex: u32| Facing::Smooth(hex).material();
    let fan = |s: &mut Sketch, stone: Material, tall: f32, lean: f32| {
        s.cut_out(&[(left, top), (right, top), (right + lean, top + tall), (left - lean, top + tall)], 0.0, 0.02, stone);
    };
    let around = |s: &mut Sketch, stone: Material| {
        let by = 0.13;
        s.boxed([left - by, left], [v - 0.02, top + by], [0.0, 0.045], stone);
        s.boxed([right, right + by], [v - 0.02, top + by], [0.0, 0.045], stone);
        s.boxed([left, right], [top, top + by], [0.0, 0.045], stone);
    };
    match head {
        Head::Plain => {}
        Head::Bricks(hex) => fan(s, Material { surface: Surface::Brick, ..Facing::Brick(hex).material() }, 0.225, 0.06),
        Head::Lintel(hex) => s.boxed([left - 0.12, right + 0.12], [top, top + 0.2], [0.0, 0.02], smooth(hex)),
        Head::Splayed(hex) => fan(s, smooth(hex), 0.27, 0.12),
        Head::Keyed(hex) => {
            fan(s, smooth(hex), 0.27, 0.12);
            let middle = 0.5 * (left + right);
            s.cut_out(&[(middle - 0.08, top - 0.02), (middle + 0.08, top - 0.02), (middle + 0.12, top + 0.36), (middle - 0.12, top + 0.36)], 0.0, 0.05, smooth(hex));
        }
        Head::Moulded(hex) => around(s, smooth(hex)),
        Head::Hood(hex) => {
            let stone = smooth(hex);
            around(s, stone);
            for at in [left - 0.12, right + 0.02] {
                s.boxed([at, at + 0.1], [top + 0.13, top + 0.32], [0.0, 0.12], stone);
            }
            s.boxed([left - 0.24, right + 0.24], [top + 0.32, top + 0.43], [0.0, 0.2], stone);
        }
        Head::Pediment(hex) => {
            let stone = smooth(hex);
            around(s, stone);
            s.boxed([left - 0.22, right + 0.22], [top + 0.13, top + 0.23], [0.0, 0.15], stone);
            let rise = 0.16 * (right - left + 0.44);
            s.cut_out(&[(left - 0.22, top + 0.23), (right + 0.22, top + 0.23), (0.5 * (left + right), top + 0.23 + rise)], 0.0, 0.12, stone);
        }
        Head::Round(hex) => {
            let radius = 0.5 * (right - left);
            spandrels(s, [left, right], top, -BACK, wall, wall);
            ring(s, 0.5 * (left + right), top - radius, radius, 0.16, 0.03, smooth(hex));
        }
    }
}

/// Stands a bay out from a wall, its middle at `u` and its foot at `v`.
pub fn bay(works: &mut Works, frame: Frame, u: f32, v: f32, bay: &Bay) {
    let (half, deep) = (0.5 * bay.wide, bay.deep);
    let round: Vec<(f32, f32)> = match bay.plan {
        Plan::Square => vec![(u - half, 0.0), (u - half, deep), (u + half, deep), (u + half, 0.0)],
        Plan::Canted => vec![(u - half, 0.0), (u - half + 0.8 * deep, deep), (u + half - 0.8 * deep, deep), (u + half, 0.0)],
        Plan::Bow => (0..=6)
            .map(|k| {
                let angle = std::f32::consts::PI * (1.0 - k as f32 / 6.0);
                (u + half * angle.cos(), deep * angle.sin())
            })
            .collect(),
    };
    let top = v + bay.tall;
    let panels = bay.panels.material();
    let mut s = Sketch::new(frame);
    for pair in round.windows(2) {
        let side = askew(frame, pair[0], pair[1]);
        let long = (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
        let mut f = Sketch::new(side);
        // a light takes what's between two thin posts, and where a side's too thin for one it's all panel
        let post = if long > 0.4 { 0.05 } else { 0.5 * long };
        let mut at = v;
        for &(sill, head) in bay.storeys {
            f.front([0.0, long], [at, v + sill], 0.0, panels);
            f.boxed([-0.02, long + 0.02], [v + sill - 0.07, v + sill], [0.0, 0.05], panels);
            if post < 0.4 * long {
                f.front([0.0, post], [v + sill, v + head], 0.0, panels);
                f.front([long - post, long], [v + sill, v + head], 0.0, panels);
                let lit = [post, long - post];
                let lights = match (bay.glazing, long < 1.0) {
                    (Glazing::Lights(_, top), true) => Glazing::Lights(1, top),
                    (Glazing::Small(_, across, up), true) => Glazing::Small(1, across, up),
                    (all, _) => all,
                };
                glazing(&mut f, lit, [v + sill, v + head], -0.05, lights, paint(bay.joinery));
            } else {
                f.front([0.0, long], [v + sill, v + head], 0.0, panels);
            }
            at = v + head;
        }
        f.front([0.0, long], [at, top], 0.0, panels);
        f.boxed([-0.04, long + 0.04], [top - 0.14, top], [0.0, 0.09], panels);
        s.append(f);
    }
    // what's over it slopes back up to the wall, and underneath it's flat
    let lead = Material::new(crate::shop::goods::ink(bay.roof.0) * 0.8, 0.7, 0.1, Surface::Plain);
    let ridge = [[u + 0.55 * half, top + bay.roof.1, 0.01], [u - 0.55 * half, top + bay.roof.1, 0.01]];
    if bay.roof.1 > 0.05 && bay.plan == Plan::Canted {
        let e = 0.09;
        s.face(&[[round[1].0 - e, top, deep + e], [round[2].0 + e, top, deep + e], ridge[0], ridge[1]], lead);
        s.face(&[[round[0].0 - e, top, 0.0], [round[1].0 - e, top, deep + e], ridge[1]], lead);
        s.face(&[[round[2].0 + e, top, deep + e], [round[3].0 + e, top, 0.0], ridge[0]], lead);
    } else {
        let lid: Vec<[f32; 3]> = round.iter().rev().map(|&(u, w)| [u, top + if w < 0.02 { bay.roof.1 } else { 0.0 }, w]).collect();
        s.face(&lid.iter().rev().copied().collect::<Vec<_>>(), lead);
    }
    let foot: Vec<[f32; 3]> = round.iter().rev().map(|&(u, w)| [u, v, w]).collect();
    s.face(&foot, panels);
    let points: Vec<Vec3> = round.iter().flat_map(|&(u, w)| [frame.at(u, v, w - 0.01), frame.at(u, top, w - 0.01)]).collect();
    works.convex(&points, s.mesh, stuff::SASH);
}
