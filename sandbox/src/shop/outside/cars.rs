//! The cars parked along the kerbs: small hatchbacks, family ones, a tall one, a saloon and a van, each drawn as one closed body
//! with dark glass, as there's nobody in them to see. The ones that are driven are the engine's own.

use super::fascias::{self, Hand};
use super::scene::Frame;
use super::works::Sketch;
use glengine::glam::{Vec2, Vec3};
use glengine::render::{Material, MeshData, Surface};
use glengine::tube;
use std::f32::consts::{PI, TAU};

/// One of them, facing +z with its wheels on the ground at the origin. Lengths are metres, and places along it go from the tail
/// forward.
pub struct Shape {
    long: f32,
    half: f32,
    tall: f32,
    wheel: f32,
    axles: [f32; 2],
    /// How square its corners are seen from above, at the tail and the nose: a circle's 2, and more is squarer.
    corners: [f32; 2],
    /// How high the edge between its sides and its bonnet is, along it.
    belt: &'static [(f32, f32)],
    /// The feet of the back window and the windscreen, and their tops.
    feet: [f32; 2],
    tops: [f32; 2],
    /// How wide the cabin is at its foot and at the roof beside the body.
    cabin: [f32; 2],
    /// What the cabin's side is, a share of the way along from the back: glass or not up to each of these.
    side: &'static [(f32, bool)],
    /// Where its doors shut.
    shuts: &'static [f32],
    sill: f32,
    /// Black plastic round the bottom.
    clad: bool,
}

const HATCH_SIDE: &[(f32, bool)] = &[(0.13, false), (0.45, true), (0.49, false), (0.94, true), (1.0, false)];

pub const SHAPES: [Shape; 6] = [
    // a supermini
    Shape {
        long: 3.98, half: 0.86, tall: 1.46, wheel: 0.305, axles: [-1.29, 1.22], corners: [6.0, 3.6],
        belt: &[(-2.0, 0.98), (-1.1, 0.975), (0.75, 0.91), (1.5, 0.82), (2.0, 0.66)],
        feet: [-1.9, 1.02], tops: [-1.5, 0.22], cabin: [0.915, 0.71], side: HATCH_SIDE, shuts: &[-0.98, -0.12, 0.86], sill: 0.2, clad: false,
    },
    // a family hatchback
    Shape {
        long: 4.3, half: 0.9, tall: 1.45, wheel: 0.32, axles: [-1.36, 1.27], corners: [6.0, 3.8],
        belt: &[(-2.15, 0.97), (-1.2, 0.965), (0.8, 0.9), (1.6, 0.81), (2.15, 0.66)],
        feet: [-2.0, 1.02], tops: [-1.45, 0.16], cabin: [0.915, 0.7], side: HATCH_SIDE, shuts: &[-1.0, -0.12, 0.88], sill: 0.19, clad: false,
    },
    // a tall one
    Shape {
        long: 4.42, half: 0.915, tall: 1.63, wheel: 0.345, axles: [-1.35, 1.31], corners: [6.5, 4.4],
        belt: &[(-2.21, 1.08), (-1.2, 1.07), (0.8, 1.02), (1.6, 0.95), (2.21, 0.8)],
        feet: [-2.02, 1.04], tops: [-1.55, 0.2], cabin: [0.92, 0.73], side: HATCH_SIDE, shuts: &[-1.0, -0.1, 0.9], sill: 0.27, clad: true,
    },
    // a saloon
    Shape {
        long: 4.62, half: 0.9, tall: 1.43, wheel: 0.325, axles: [-1.42, 1.38], corners: [5.0, 3.8],
        belt: &[(-2.31, 0.95), (-1.3, 0.96), (0.85, 0.89), (1.7, 0.8), (2.31, 0.66)],
        feet: [-1.72, 1.08], tops: [-0.95, 0.2], cabin: [0.9, 0.68], side: &[(0.17, false), (0.45, true), (0.49, false), (0.95, true), (1.0, false)], shuts: &[-0.98, -0.1, 0.92], sill: 0.18, clad: false,
    },
    // an estate
    Shape {
        long: 4.6, half: 0.9, tall: 1.48, wheel: 0.325, axles: [-1.38, 1.37], corners: [6.5, 3.8],
        belt: &[(-2.3, 0.97), (-1.3, 0.965), (0.85, 0.9), (1.7, 0.81), (2.3, 0.66)],
        feet: [-2.2, 1.08], tops: [-1.85, 0.2], cabin: [0.91, 0.71], side: &[(0.07, false), (0.3, true), (0.33, false), (0.6, true), (0.63, false), (0.95, true), (1.0, false)], shuts: &[-1.0, -0.08, 0.92], sill: 0.18, clad: false,
    },
    // a small van
    Shape {
        long: 4.4, half: 0.9, tall: 1.83, wheel: 0.32, axles: [-1.4, 1.36], corners: [9.0, 3.8],
        belt: &[(-2.2, 1.1), (0.7, 1.06), (1.5, 0.98), (2.2, 0.74)],
        feet: [-2.16, 1.32], tops: [-2.08, 0.62], cabin: [0.97, 0.87], side: &[(0.64, false), (0.93, true), (1.0, false)], shuts: &[-0.75, 0.15, 1.12], sill: 0.2, clad: true,
    },
];

const GLASS: Material = Material::new(Vec3::new(0.014, 0.018, 0.02), 0.05, 0.0, Surface::Plain);
const TRIM: Material = Material::new(Vec3::new(0.018, 0.018, 0.02), 0.6, 0.0, Surface::Plain);
const UNDER: Material = Material::new(Vec3::splat(0.006), 0.95, 0.0, Surface::Plain);
const TYRE: Material = Material::new(Vec3::splat(0.022), 0.85, 0.0, Surface::Plain);
const ALLOY: Material = Material::new(Vec3::new(0.5, 0.51, 0.53), 0.3, 0.9, Surface::Metal);
const HEADLAMP: Material = Material::new(Vec3::new(0.5, 0.52, 0.54), 0.06, 0.35, Surface::Plain);
const TAIL_LAMP: Material = Material::new(Vec3::new(0.3, 0.008, 0.01), 0.08, 0.0, Surface::Plain);

/// How far up its side each line round the body is, and how far in from its widest.
const LINES: [(f32, f32); 7] = [(0.0, 0.045), (0.17, 0.012), (0.36, 0.0), (0.56, 0.002), (0.78, 0.014), (0.94, 0.03), (1.0, 0.062)];

fn along(line: &[(f32, f32)], at: f32) -> f32 {
    let k = line.windows(2).position(|pair| at <= pair[1].0).unwrap_or(line.len() - 2);
    let ((a, y), (b, z)) = (line[k], line[k + 1]);
    y + (z - y) * ((at - a) / (b - a)).clamp(0.0, 1.0)
}

/// A sheet over a grid of points, smooth across it, each square of it in what `of` says or left out. It faces away from `inside`.
fn sheet(mesh: &mut MeshData, grid: &[Vec<Vec3>], inside: Vec3, of: impl Fn(usize, usize) -> Option<Material>) {
    let (rows, columns) = (grid.len(), grid[0].len());
    let normal = |i: usize, j: usize| {
        let down = grid[(i + 1).min(rows - 1)][j] - grid[i.saturating_sub(1)][j];
        let across = grid[i][(j + 1).min(columns - 1)] - grid[i][j.saturating_sub(1)];
        let mut n = down.cross(across);
        if grid[i][j].x.abs() < 1e-4 {
            // the other half carries on from here
            n.x = 0.0;
        }
        let n = n.normalize_or(Vec3::Y);
        if n.dot(grid[i][j] - inside) < 0.0 { -n } else { n }
    };
    for i in 0..rows - 1 {
        for j in 0..columns - 1 {
            let Some(material) = of(i, j) else { continue };
            let mut corners = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
            let at = corners.map(|(i, j)| grid[i][j]);
            let turn = (at[2] - at[0]).cross(at[3] - at[1]);
            if turn.length_squared() < 1e-12 {
                continue;
            }
            if turn.dot(at[0] - inside) < 0.0 {
                corners.reverse();
            }
            let base = mesh.vertices.len() as u32;
            for (i, j) in corners {
                mesh.add_vertex(grid[i][j], normal(i, j), material);
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
        }
    }
}

/// A rounded lump, for the backs of mirrors and door handles.
fn lump(mesh: &mut MeshData, at: Vec3, half: Vec3, material: Material) {
    let round = |v: f32| v.signum() * v.abs().powf(0.5);
    let grid: Vec<Vec<Vec3>> = (0..=4)
        .map(|i| PI * i as f32 / 4.0)
        .map(|a| (0..=8).map(|j| TAU * j as f32 / 8.0).map(|b| at + half * Vec3::new(round(a.sin() * b.cos()), round(a.cos()), round(a.sin() * b.sin()))).collect())
        .collect();
    sheet(mesh, &grid, at, |_, _| Some(material));
}

impl Shape {
    /// Half how wide it is from above at a place along it.
    fn plan(&self, z: f32) -> f32 {
        let n = self.corners[(z > 0.0) as usize];
        self.half * (1.0 - (2.0 * z.abs() / self.long).min(1.0).powf(n)).powf(1.0 / n)
    }

    /// Which way its side faces there, seen from above.
    fn facing(&self, x: f32, z: f32) -> Vec2 {
        let n = self.corners[(z > 0.0) as usize];
        let end = 0.5 * self.long;
        Vec2::new((x / self.half).powf(n - 1.0) / self.half, z.signum() * (z.abs() / end).powf(n - 1.0) / end).normalize_or(Vec2::X)
    }

    fn arch(&self) -> f32 {
        self.wheel + 0.055
    }

    /// How low its side comes at a place along it: down to the sill, or to the top of the arch over a wheel.
    fn foot(&self, z: f32) -> f32 {
        let over = self.axles.iter().map(|axle| self.arch().powi(2) - (z - axle).powi(2)).fold(f32::MIN, f32::max);
        if over >= 0.0 { self.wheel + over.sqrt() } else { self.sill }
    }

    /// Where its right side is seen from above, from the middle of the tail round to the middle of the nose.
    fn round(&self) -> Vec<(f32, f32)> {
        let end = 0.5 * self.long;
        let z_at = |x: f32, n: f32| end * (1.0 - x.powf(n)).powf(1.0 / n);
        let mut places: Vec<f32> = (0..=4).map(|k| -0.8 * end + 1.6 * end * k as f32 / 4.0).collect();
        for x in [0.88, 0.94, 0.98] {
            places.extend([-z_at(x, self.corners[0]), z_at(x, self.corners[1])]);
        }
        for axle in self.axles {
            places.extend((0..=8).map(|k| axle - self.arch() * (PI * k as f32 / 8.0).cos()));
            places.extend([axle - self.arch() - 0.004, axle + self.arch() + 0.004]);
        }
        places.extend(self.shuts);
        places.retain(|&z| self.plan(z) > 0.8 * self.half);
        places.sort_by(f32::total_cmp);
        places.dedup_by(|a, b| *a - *b < 0.002);
        let tail = [0.0, 0.3, 0.55, 0.72, 0.8].map(|x| (x * self.half, -z_at(x, self.corners[0])));
        let nose = [0.8, 0.7, 0.55, 0.3, 0.0].map(|x| (x * self.half, z_at(x, self.corners[1])));
        tail.into_iter().chain(places.into_iter().map(|z| (self.plan(z), z))).chain(nose).collect()
    }

    /// Half of it, the side towards +x, in `paint`.
    fn right_half(&self, paint: Material) -> MeshData {
        let mut mesh = MeshData::default();
        let end = 0.5 * self.long;
        let round = self.round();
        let skirt = if self.clad { TRIM } else { paint };
        let side = |(x, z): (f32, f32), up: f32| {
            let belt = along(self.belt, z);
            let share = ((up - self.sill) / (belt - self.sill)).clamp(0.0, 1.0);
            let k = LINES.windows(2).position(|pair| share <= pair[1].0).unwrap_or(LINES.len() - 2);
            let ((a, p), (b, q)) = (LINES[k], LINES[k + 1]);
            let out = self.facing(x, z) * (p + (q - p) * (share - a) / (b - a));
            Vec3::new((x - out.x).max(0.0), up, z - out.y)
        };
        let body: Vec<Vec<Vec3>> = LINES
            .iter()
            .map(|&(share, _)| round.iter().map(|&at| { let foot = self.foot(at.1); side(at, foot + (along(self.belt, at.1) - foot) * share) }).collect())
            .collect();
        let middle = Vec3::new(0.0, 0.55, 0.0);
        sheet(&mut mesh, &body, middle, |i, j| {
            let (x, z) = (0.5 * (round[j].0 + round[j + 1].0) / self.half, 0.5 * (round[j].1 + round[j + 1].1));
            let arch = self.foot(z) > self.sill + 0.01;
            let (nose, tail) = (z > 0.0 && x < 0.97 && z > self.axles[1] + self.arch(), z < 0.0 && x < 0.97 && z < self.axles[0] - self.arch());
            Some(match i {
                0 if nose || tail => TRIM,
                0 if arch || self.clad => skirt,
                1 | 2 if nose && x < 0.62 => TRIM,
                4 if nose && x < 0.5 => TRIM,
                4 if nose => HEADLAMP,
                3 | 4 if tail && x > 0.62 => TAIL_LAMP,
                _ => paint,
            })
        });
        // the insides of the wheel arches, and the dark underneath
        let lining: Vec<Vec<Vec3>> = [0.0, 0.3].iter().map(|&deep: &f32| round.iter().enumerate().map(|(j, _)| body[0][j] - Vec3::X * deep.min(body[0][j].x)).collect()).collect();
        for j in 0..round.len() - 1 {
            let z = 0.5 * (round[j].1 + round[j + 1].1);
            let Some(axle) = self.axles.into_iter().find(|axle| (z - axle).abs() < self.arch()) else { continue };
            let points = [lining[0][j], lining[0][j + 1], lining[1][j + 1], lining[1][j]];
            let normal = Vec3::new(0.0, self.wheel - points[0].y, axle - z).normalize_or(Vec3::NEG_Y);
            add_facing(&mut mesh, &points, normal, UNDER);
            let (a, b) = (lining[1][j], lining[1][j + 1]);
            add_facing(&mut mesh, &[Vec3::new(a.x, self.sill, a.z), Vec3::new(b.x, self.sill, b.z), b, a], Vec3::X, UNDER);
        }
        for ends in [[-end + 0.12, self.axles[0] - self.arch()], [self.axles[0] + self.arch(), self.axles[1] - self.arch()], [self.axles[1] + self.arch(), end - 0.12], [-end + 0.12, end - 0.12]] {
            let wide = if ends[1] - ends[0] > 0.9 * self.long { self.half - 0.35 } else { self.half - 0.12 };
            add_facing(&mut mesh, &[Vec3::new(0.0, self.sill, ends[0]), Vec3::new(wide, self.sill, ends[0]), Vec3::new(wide, self.sill, ends[1]), Vec3::new(0.0, self.sill, ends[1])], Vec3::NEG_Y, UNDER);
        }
        // bonnet and boot, from side to side
        let top = body.last().unwrap();
        let deck: Vec<Vec<Vec3>> = [1.0, 0.86, 0.5, 0.0]
            .iter()
            .map(|&share| {
                top.iter()
                    .map(|p| {
                        let crown = 0.075 * (1.0 - (p.z.abs() / end).powi(8)).max(0.0) * (1.0 - share * share);
                        Vec3::new(p.x * share, p.y + crown, p.z)
                    })
                    .collect()
            })
            .collect();
        sheet(&mut mesh, &deck, middle, |_, _| Some(paint));
        self.cabin(&mut mesh, paint);
        self.shut_lines(&mut mesh, &side, paint);
        for axle in self.axles {
            wheel(&mut mesh, Vec3::new(self.half - 0.03, self.wheel, axle), self.wheel);
        }
        mesh
    }

    /// The cabin's side `f` of the way along from the back and `h` of the way up it.
    fn beside(&self, f: f32, h: f32) -> Vec3 {
        let place = |ends: [f32; 2]| ends[0] + (ends[1] - ends[0]) * f;
        let (foot, top) = (place(self.feet), place(self.tops));
        let z = foot + (top - foot) * h;
        let low = along(self.belt, foot) + 0.01;
        let high = self.tall - 0.085;
        let wide = self.cabin[0] + (self.cabin[1] - self.cabin[0]) * h.powf(1.35);
        Vec3::new(wide * self.plan(0.86 * z), low + (high - low) * h, z)
    }

    fn cabin(&self, mesh: &mut MeshData, paint: Material) {
        let middle = Vec3::new(0.0, 0.9, 0.5 * (self.tops[0] + self.tops[1]));
        let ups = [0.0, 0.07, 0.36, 0.65, 0.93, 1.0];
        let ends: Vec<f32> = std::iter::once(0.0).chain(self.side.iter().map(|&(to, _)| to)).collect();
        let side: Vec<Vec<Vec3>> = ups.iter().map(|&h| ends.iter().map(|&f| self.beside(f, h)).collect()).collect();
        sheet(mesh, &side, middle, |i, j| {
            let post = !self.side[j].1;
            // the posts between two windows are black, and those at the ends are the car's own
            let between = j > 0 && j + 1 < self.side.len();
            Some(if (1..4).contains(&i) && !post { GLASS } else if (1..4).contains(&i) && between { TRIM } else { paint })
        });
        // front and back windows, bowed out in the middle
        for (f, bow) in [(0.0, -0.07), (1.0, 0.13)] {
            let across = [1.0, 0.93, 0.6, 0.0];
            let grid: Vec<Vec<Vec3>> = ups
                .iter()
                .map(|&h| {
                    let edge = self.beside(f, h);
                    across.iter().map(|&x| Vec3::new(edge.x * x, edge.y + 0.075 * h * (1.0 - x * x), edge.z + bow * (1.0 - x * x))).collect()
                })
                .collect();
            sheet(mesh, &grid, middle, |i, j| Some(if j == 0 { paint } else if i == 0 { TRIM } else if i == 4 { if f > 0.5 { TRIM } else { paint } } else if self.tall > 1.75 && f < 0.5 { paint } else { GLASS }));
        }
        let roof: Vec<Vec<Vec3>> = [1.0, 0.85, 0.5, 0.0]
            .iter()
            .map(|&x: &f32| {
                (0..=6)
                    .map(|k| k as f32 / 6.0)
                    .map(|f| {
                        let edge = self.beside(f, 1.0);
                        let bow = (-0.07 * (1.0 - f) + 0.13 * f) * (1.0 - x * x) * (2.0 * f - 1.0).abs();
                        Vec3::new(edge.x * x, edge.y + 0.075 * (1.0 - x * x) + 0.03 * (PI * f).sin(), edge.z + bow)
                    })
                    .collect()
            })
            .collect();
        sheet(mesh, &roof, middle, |_, _| Some(paint));
    }

    /// The gaps round its doors, their handles, and the mirror.
    fn shut_lines(&self, mesh: &mut MeshData, side: &impl Fn((f32, f32), f32) -> Vec3, paint: Material) {
        for &z in self.shuts {
            let belt = along(self.belt, z);
            let foot = self.foot(z).max(self.sill + 0.06);
            let line: Vec<Vec3> = (0..=5).map(|k| side((self.plan(z), z), foot + (belt - foot) * k as f32 / 5.0) + Vec3::X * 0.002).collect();
            for pair in line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let wide = Vec3::Z * 0.005;
                add_facing(mesh, &[a - wide, a + wide, b + wide, b - wide], Vec3::X, UNDER);
            }
        }
        for &z in &self.shuts[..self.shuts.len() - 1] {
            let up = along(self.belt, z) - 0.13;
            lump(mesh, side((self.plan(z), z + 0.14), up) + Vec3::X * 0.012, Vec3::new(0.016, 0.017, 0.085), paint);
        }
        let front = *self.shuts.last().unwrap() - 0.12;
        let foot = Vec3::new(self.plan(front) + 0.06, along(self.belt, front) + 0.09, front);
        lump(mesh, foot, Vec3::new(0.09, 0.065, 0.055), paint);
        add_facing(mesh, &[(-0.075, -0.045), (0.075, -0.045), (0.075, 0.05), (-0.075, 0.05)].map(|(x, y)| foot + Vec3::new(x, y, -0.057)), Vec3::NEG_Z, ALLOY);
    }
}

/// A flat face looking the way of `normal`, whichever way round its corners are given.
fn add_facing(mesh: &mut MeshData, points: &[Vec3; 4], normal: Vec3, material: Material) {
    let mut points = *points;
    if (points[2] - points[0]).cross(points[3] - points[1]).dot(normal) < 0.0 {
        points.reverse();
    }
    mesh.add_polygon(&points, normal, material);
}

/// A tyre with an alloy of five double spokes in it, its outside at `at`.
fn wheel(mesh: &mut MeshData, at: Vec3, radius: f32) {
    let round = |r: f32, a: f32, x: f32| at + Vec3::new(x, r * a.sin(), r * a.cos());
    mesh.append(&tube(at - Vec3::X * 0.2, at, radius, radius, 24, TYRE));
    let ring = |mesh: &mut MeshData, from: (f32, f32), to: (f32, f32), material: Material| {
        for k in 0..24 {
            let (a, b) = (TAU * k as f32 / 24.0, TAU * (k + 1) as f32 / 24.0);
            let points = [round(from.0, a, from.1), round(from.0, b, from.1), round(to.0, b, to.1), round(to.0, a, to.1)];
            add_facing(mesh, &points, Vec3::X, material);
        }
    };
    let rim = 0.72 * radius;
    ring(mesh, (radius, 0.002), (rim, 0.008), TYRE);
    ring(mesh, (rim, 0.01), (0.9 * rim, 0.006), ALLOY);
    ring(mesh, (0.9 * rim, 0.004), (0.0, 0.004), UNDER);
    for k in 0..10 {
        let a = TAU * (k / 2) as f32 / 5.0 + if k % 2 == 0 { -0.16 } else { 0.16 };
        let (inner, outer) = (0.24 * rim, 0.92 * rim);
        let points = [round(inner, a - 0.3, 0.012), round(outer, a - 0.055, 0.007), round(outer, a + 0.055, 0.007), round(inner, a + 0.3, 0.012)];
        add_facing(mesh, &points, Vec3::X, ALLOY);
    }
    ring(mesh, (0.26 * rim, 0.014), (0.0, 0.014), ALLOY);
}

/// One of them in a colour, with its plates on.
pub fn parked(shape: &Shape, color: Vec3, plate: &str) -> MeshData {
    let mut mesh = shape.right_half(Material::new(color, 0.1, 0.15, Surface::Paint));
    let mut other = mesh.clone();
    for v in &mut other.vertices {
        v.position[0] = -v.position[0];
        v.rest[0] = -v.rest[0];
        v.normal[0] = -v.normal[0];
    }
    for t in other.indices.as_chunks_mut::<3>().0 {
        t.swap(1, 2);
    }
    mesh.append(&other);
    let ink = Material::new(Vec3::splat(0.01), 0.5, 0.0, Surface::Plain);
    for (z, up, out, card) in [(0.5 * shape.long, shape.sill + 0.17, Vec3::Z, Vec3::new(0.7, 0.7, 0.68)), (-0.5 * shape.long, along(shape.belt, -2.0) - 0.24, Vec3::NEG_Z, Vec3::new(0.72, 0.5, 0.02))] {
        let mut s = Sketch::new(Frame { origin: Vec3::new(0.0, up, z), along: Vec3::Y.cross(out), out });
        s.boxed([-0.26, 0.26], [0.0, 0.111], [-0.05, 0.004], Material::new(card, 0.35, 0.0, Surface::Plain));
        fascias::centred(&mut s, plate, [-0.25, 0.25], (0.018, 0.005), 0.075, Hand::Sans, ink, 0.0);
        mesh.append(&s.mesh);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parked_car_is_as_big_as_it_says_and_cheap_enough_for_a_street_of_them() {
        for shape in &SHAPES {
            let mesh = parked(shape, Vec3::ONE, "BQ12 IZV");
            let (low, high) = mesh.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
            assert!(low.is_finite() && high.is_finite());
            assert!(low.y.abs() < 0.01 && (high.y - shape.tall).abs() < 0.04, "stands from {} to {}", low.y, high.y);
            assert!((high.z - low.z - shape.long).abs() < 0.05, "{} long", high.z - low.z);
            assert!(mesh.vertices.iter().all(|v| (Vec3::from(v.normal).length() - 1.0).abs() < 0.01));
            let triangles = mesh.indices.len() / 3;
            assert!(triangles < 5000, "{triangles} triangles");
        }
    }
}
