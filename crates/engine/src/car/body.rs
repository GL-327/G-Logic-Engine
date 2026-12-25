//! The outlines of the closed bodies and the greenhouse built on them. Every figure here that isn't a
//! published overall dimension (length, width, height, wheelbase, wheel size) is an estimate of the
//! side-profile stations of the cars these were modelled on. Heights are metres above the ground, `x` is metres
//! back from the front bumper's foremost point, and the cars are built in `z`, which is `zf - x`.

use super::*;

/// A cubic through `(x, y)` stations with Catmull-Rom slopes, level beyond the first and last.
/// It passes through every station, and the slope at one is the chord between its neighbours' heights,
/// which keeps a straight run of stations straight and rounds a corner without overshooting.
pub(super) fn through(stations: &[(f32, f32)], x: f32) -> f32 {
    let n = stations.len();
    if x <= stations[0].0 {
        return stations[0].1;
    }
    if x >= stations[n - 1].0 {
        return stations[n - 1].1;
    }
    let i = stations.windows(2).position(|w| x < w[1].0).unwrap_or(n - 2);
    let slope = |k: usize| {
        let (a, b) = (stations[k.saturating_sub(1)], stations[(k + 1).min(n - 1)]);
        (b.1 - a.1) / (b.0 - a.0)
    };
    let ((x0, y0), (x1, y1)) = (stations[i], stations[i + 1]);
    let h = x1 - x0;
    let t = (x - x0) / h;
    let (m0, m1) = (slope(i) * h, slope(i + 1) * h);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * m0 + (3.0 * t2 - 2.0 * t3) * y1 + (t3 - t2) * m1
}

/// How far the roof's edge sits below its middle, and the glass below that edge, m.
const ROOF_CROWN: f32 = 0.03;
const RAIL: f32 = 0.075;
/// The side glass is set in this far from the skin at the belt, m.
const GLASS_SET: f32 = 0.012;

/// Where along a side window's edge a point is.
#[derive(Clone, Copy)]
pub(super) enum Level {
    Belt,
    /// This far above the belt.
    Above(f32),
    /// The top of the glass: `RAIL` below the roof's edge.
    Glass,
    /// The roof's edge.
    Roof,
}

pub(super) type Edge = &'static [(f32, Level)];

/// A closed body's outline: its centre line, its belt and its roof, as stations along the car.
pub(super) struct Outline {
    pub zf: f32,
    pub top: &'static [(f32, f32)],
    pub belt: &'static [(f32, f32)],
    pub roof_hw: &'static [(f32, f32)],
    /// The skin's half width at `z` and `y`, for the belt to set the glass from.
    pub skin: fn(f32, f32, bool) -> f32,
}

impl Outline {
    pub fn x(&self, z: f32) -> f32 {
        self.zf - z
    }

    pub fn top(&self, z: f32) -> f32 {
        through(self.top, self.zf - z)
    }

    pub fn belt(&self, z: f32) -> f32 {
        through(self.belt, self.zf - z)
    }

    pub fn roof_hw(&self, z: f32) -> f32 {
        through(self.roof_hw, self.zf - z)
    }

    fn roof_edge(&self, z: f32) -> f32 {
        self.top(z) - ROOF_CROWN
    }

    /// The roof panel: `u` across from -1 to 1.
    pub fn roof_pt(&self, u: f32, z: f32) -> Vec3 {
        Vec3::new(u * self.roof_hw(z), self.top(z) - ROOF_CROWN * u * u, z)
    }

    /// How far out the side glass is at `z` and height `y`: it leans in from the belt to the roof's edge.
    pub fn glass_hw(&self, z: f32, y: f32) -> f32 {
        let (b, r) = (self.belt(z), self.roof_edge(z));
        let t = ((y - b) / (r - b).max(0.05)).clamp(0.0, 1.0);
        let at_belt = (self.skin)(z, b, true) - GLASS_SET;
        at_belt + (self.roof_hw(z) - at_belt) * t
    }

    /// A point on the leaning side of the greenhouse.
    pub fn cab(&self, side: f32, x: f32, level: Level) -> Vec3 {
        let z = self.zf - x;
        let (b, r) = (self.belt(z), self.roof_edge(z));
        let y = match level {
            Level::Belt => b,
            Level::Above(d) => b + d,
            Level::Glass => r - RAIL,
            Level::Roof => r,
        };
        Vec3::new(side * self.glass_hw(z, y), y, z)
    }

    pub fn edge(&self, side: f32, stations: Edge) -> Vec<Vec3> {
        stations.iter().map(|&(x, level)| self.cab(side, x, level)).collect()
    }

    /// A point at half width `hw`, `x` back and height `y`.
    pub fn at(&self, hw: f32, x: f32, y: f32) -> Vec3 {
        Vec3::new(hw, y, self.zf - x)
    }
}

/// What a cabin is made of from front to back: the windscreen, windows with pillars between them, and the
/// rear glass. Each pillar is a ribbon between two panes' edges, so there is nothing between a pane and a pillar.
pub(super) struct Cabin {
    pub body: &'static Outline,
    /// Windscreen bottom and top corners: x, y and half width.
    pub screen: [(f32, f32, f32); 2],
    /// Each side window's front and rear edge, from the front.
    pub windows: &'static [[Edge; 2]],
    /// Where the roof starts and ends along the car.
    pub roof_x: (f32, f32),
    /// Rear glass bottom and top corners.
    pub back: [(f32, f32, f32); 2],
    /// Where the last pillar ends, behind the last window.
    pub sail: Edge,
}

impl Cabin {
    fn corner(&self, side: f32, (x, y, hw): (f32, f32, f32)) -> Vec3 {
        let p = self.body.at(hw, x, y);
        Vec3::new(p.x * side, p.y, p.z)
    }

    /// The windscreen's side edge, bottom to top.
    pub fn screen_edge(&self, side: f32) -> Vec<Vec3> {
        self.screen.iter().map(|&c| self.corner(side, c)).collect()
    }

    pub fn screen_corners(&self) -> [Vec3; 4] {
        let [b, t] = self.screen;
        [self.corner(-1.0, b), self.corner(1.0, b), self.corner(1.0, t), self.corner(-1.0, t)]
    }

    pub fn back_corners(&self) -> [Vec3; 4] {
        let [b, t] = self.back;
        [self.corner(-1.0, b), self.corner(1.0, b), self.corner(1.0, t), self.corner(-1.0, t)]
    }

    /// The rear glass's side edge, bottom to top.
    pub fn back_edge(&self, side: f32) -> Vec<Vec3> {
        self.back.iter().map(|&c| self.corner(side, c)).collect()
    }

    pub fn window(&self, side: f32, i: usize) -> [Vec<Vec3>; 2] {
        self.windows[i].map(|e| self.body.edge(side, e))
    }

    pub fn sail(&self, side: f32) -> Vec<Vec3> {
        self.body.edge(side, self.sail)
    }

    /// The pillars, front to back, as the pair of edges each runs between: the A pillar from the windscreen to
    /// the first window, one between each pair of windows, and the last from the last window to the sail.
    pub fn pillars(&self, side: f32) -> Vec<[Vec<Vec3>; 2]> {
        let mut pillars = vec![[self.screen_edge(side), self.window(side, 0)[0].clone()]];
        for i in 1..self.windows.len() {
            pillars.push([self.window(side, i - 1)[1].clone(), self.window(side, i)[0].clone()]);
        }
        let last = self.windows.len() - 1;
        pillars.push([self.window(side, last)[1].clone(), self.sail(side)]);
        pillars
    }

    /// The rail along the glass's top edge and the roof's, from the windscreen's corner to the sail's top.
    pub fn rail(&self, side: f32) -> [Vec<Vec3>; 2] {
        let body = self.body;
        let (x0, x1) = self.roof_x;
        let first = self.window(side, 0)[0][1];
        let last = self.sail(side)[1];
        let (from, to) = (body.zf - first.z, body.zf - last.z);
        let mut glass = vec![self.corner(side, self.screen[1]), first];
        let mut roof = Vec::new();
        for k in 0..=12 {
            let x = x0 + (x1 - x0) * k as f32 / 12.0;
            roof.push(body.cab(side, x, Level::Roof));
            if x > from && x < to {
                glass.push(body.cab(side, x, Level::Glass));
            }
        }
        glass.push(last);
        [glass, roof]
    }
}

/// A body-colour ribbon between two edges, bulging out a little the way a pillar does.
pub(super) fn ribbon(mesh: &mut MeshData, a: &[Vec3], b: &[Vec3], outward: Vec3, paint: Material) {
    let n = 10;
    let (a, b) = (resample(a, n), resample(b, n));
    let out = outward.normalize_or(Vec3::Y);
    build_pillar_mesh(
        mesh,
        n - 1,
        4,
        |u, v| {
            let at = u * (n - 1) as f32;
            let i = (at as usize).min(n - 2);
            let f = at - i as f32;
            let (p, q) = (a[i].lerp(a[i + 1], f), b[i].lerp(b[i + 1], f));
            p.lerp(q, v) + out * 0.014 * 4.0 * v * (1.0 - v)
        },
        out,
        -out * 0.018,
        paint,
        TRIM,
    );
}

/// `n` points evenly spaced along a polyline.
fn resample(points: &[Vec3], n: usize) -> Vec<Vec3> {
    let mut lengths = vec![0.0f32];
    for w in points.windows(2) {
        lengths.push(lengths.last().unwrap() + (w[1] - w[0]).length());
    }
    let total = *lengths.last().unwrap();
    (0..n)
        .map(|k| {
            let s = total * k as f32 / (n - 1) as f32;
            let i = lengths.windows(2).position(|w| s <= w[1]).unwrap_or(points.len() - 2);
            let f = ((s - lengths[i]) / (lengths[i + 1] - lengths[i]).max(1e-6)).clamp(0.0, 1.0);
            points[i].lerp(points[i + 1], f)
        })
        .collect()
}

/// A pane of glass between a front and a rear edge (each bottom to top), bulging out by `camber`, with a
/// black frit border of `frit` of its size.
pub(super) fn build_pane(mesh: &mut MeshData, front: &[Vec3], rear: &[Vec3], camber: Vec3, frit: f32) {
    let (cols, rows, n) = (8usize, 3usize, 8);
    let (front, rear) = (resample(front, n), resample(rear, n));
    let eval = |u: f32, v: f32| {
        let at = v * (n - 1) as f32;
        let i = (at as usize).min(n - 2);
        let f = at - i as f32;
        let (p, q) = (front[i].lerp(front[i + 1], f), rear[i].lerp(rear[i + 1], f));
        p.lerp(q, u) + camber * 4.0 * u * (1.0 - u)
    };
    let grid: Vec<Vec<Vec3>> = (0..=rows).map(|r| (0..=cols).map(|c| eval(c as f32 / cols as f32, r as f32 / rows as f32)).collect()).collect();
    let normal = (eval(1.0, 0.0) - eval(0.0, 0.0)).cross(eval(0.0, 1.0) - eval(0.0, 0.0)).normalize_or(Vec3::Z);
    stitch_grid_toward(mesh, &grid, normal, TINTED_GLASS);
    let behind: Vec<Vec<Vec3>> = grid.iter().map(|r| r.iter().map(|&p| p - normal * 0.004).collect()).collect();
    stitch_grid_toward(mesh, &behind, -normal, TINTED_GLASS);
    if frit > 0.0 {
        let strip = |u0: f32, u1: f32, v0: f32, v1: f32, su: usize, sv: usize| -> Vec<Vec<Vec3>> {
            (0..=sv)
                .map(|r| {
                    let v = v0 + (v1 - v0) * r as f32 / sv as f32;
                    (0..=su).map(|c| eval(u0 + (u1 - u0) * c as f32 / su as f32, v) - normal * 0.002).collect()
                })
                .collect()
        };
        for g in [
            strip(0.0, 1.0, 0.0, frit, cols, 1),
            strip(0.0, 1.0, 1.0 - frit, 1.0, cols, 1),
            strip(0.0, frit, frit, 1.0 - frit, 1, rows),
            strip(1.0 - frit, 1.0, frit, 1.0 - frit, 1, rows),
        ] {
            stitch_grid_toward(mesh, &g, normal, TRIM);
        }
    }
}

pub(super) const HATCH: Outline = Outline {
    zf: 2.161,
    top: &[
        (0.08, 0.700), (0.40, 0.775), (0.80, 0.865), (1.25, 0.980), (1.65, 1.190), (2.05, 1.400),
        (2.50, 1.452), (3.10, 1.438), (3.75, 1.400), (3.92, 1.196), (4.10, 0.980), (4.22, 0.750), (4.255, 0.550),
    ],
    belt: &[
        (0.08, 0.654), (0.40, 0.729), (0.80, 0.819), (1.25, 0.930), (2.30, 0.945), (3.35, 1.000), (3.95, 1.000),
        (4.10, 0.985), (4.22, 0.800),
    ],
    roof_hw: &[(2.05, 0.600), (3.80, 0.575)],
    skin: super::hatch_side_x,
};

pub(super) const HATCH_CABIN: Cabin = Cabin {
    body: &HATCH,
    screen: [(1.27, 0.965, 0.745), (2.04, 1.395, 0.575)],
    windows: &[
        [&[(1.46, Level::Belt), (2.12, Level::Glass)], &[(2.27, Level::Belt), (2.27, Level::Glass)]],
        [&[(2.37, Level::Belt), (2.37, Level::Glass)], &[(3.35, Level::Belt), (3.12, Level::Glass)]],
    ],
    roof_x: (2.03, 3.74),
    back: [(4.08, 0.985, 0.660), (3.80, 1.375, 0.485)],
    sail: &[(3.97, Level::Belt), (3.76, Level::Roof)],
};

pub(super) const COUPE: Outline = Outline {
    zf: 2.150,
    top: &[
        (0.07, 0.660), (0.45, 0.735), (0.90, 0.840), (1.45, 0.950), (1.80, 1.140), (2.20, 1.330), (2.60, 1.369),
        (3.25, 1.300), (3.85, 0.980), (4.10, 0.960), (4.38, 0.950), (4.43, 0.962), (4.47, 0.750), (4.488, 0.550),
    ],
    belt: &[
        (0.07, 0.614), (0.45, 0.689), (0.90, 0.794), (1.45, 0.920), (2.60, 0.940), (3.40, 0.970), (4.00, 0.970),
        (4.30, 0.945), (4.43, 0.930), (4.488, 0.700),
    ],
    roof_hw: &[(2.20, 0.595), (3.25, 0.570)],
    skin: super::coupe_side_x,
};

pub(super) const COUPE_CABIN: Cabin = Cabin {
    body: &COUPE,
    screen: [(1.47, 0.945, 0.740), (2.19, 1.325, 0.570)],
    windows: &[
        [&[(1.76, Level::Belt), (2.30, Level::Glass)], &[(2.66, Level::Belt), (2.66, Level::Glass)]],
        [&[(2.76, Level::Belt), (2.76, Level::Glass)], &[(3.32, Level::Belt), (3.38, Level::Above(0.10)), (3.12, Level::Glass)]],
    ],
    roof_x: (2.18, 3.24),
    back: [(3.85, 0.975, 0.640), (3.29, 1.285, 0.490)],
    sail: &[(3.84, Level::Belt), (3.26, Level::Roof)],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The triangles of a car's painted body and its glass, in car space, with whether each is glass.
    fn skin(layout: Layout, specs: &[PartSpec]) -> Vec<([Vec3; 3], bool)> {
        let paint = layout.paint.color.to_array();
        let mut triangles = Vec::new();
        for spec in specs {
            let mesh = match spec.stuff {
                Stuff::Panel | Stuff::Shell => panel_look(layout, &spec.name).map(|(mesh, _)| mesh),
                Stuff::Windscreen | Stuff::Window => Some(glass_look(layout, &spec.name, spec.stuff)),
                Stuff::Plastic if spec.name.ends_with("bumper") => Some(bumper_look(layout, spec.name.starts_with("front"))),
                _ => None,
            };
            let Some(mesh) = mesh else { continue };
            for t in mesh.indices.chunks(3) {
                let v = [0, 1, 2].map(|k| &mesh.vertices[t[k] as usize]);
                let glass = v[0].surface == Surface::Glass as u32;
                if glass || v[0].color == paint {
                    triangles.push((v.map(|v| Vec3::from(v.position)), glass));
                }
            }
        }
        triangles
    }

    /// The highest the skin gets `x` metres back from the front, among triangles whose middle is between
    /// `lateral.0` and `lateral.1` from the centre line.
    fn height_at(skin: &[([Vec3; 3], bool)], zf: f32, x: f32, lateral: (f32, f32)) -> f32 {
        let z = zf - x;
        let mut best = f32::MIN;
        for (t, _) in skin {
            let side = (t[0].x.abs() + t[1].x.abs() + t[2].x.abs()) / 3.0;
            if side < lateral.0 || side > lateral.1 {
                continue;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if (a.z - z) * (b.z - z) <= 0.0 && a.z != b.z {
                    best = best.max(a.y + (b.y - a.y) * (z - a.z) / (b.z - a.z));
                }
            }
        }
        best
    }

    /// Looks at the car the way the published figures do: length, width, height and the stations.
    fn check(name: &str, layout: Layout, specs: &[PartSpec], body: &Outline, [length, width, height]: [f32; 3], stations: &[(f32, f32)]) {
        let (zf, centre) = (body.zf, (0.0, 0.15));
        let skin = skin(layout, specs);
        let points = || skin.iter().flat_map(|(t, _)| *t);
        let front = points().map(|p| zf - p.z).fold(f32::MAX, f32::min);
        let back = points().map(|p| zf - p.z).fold(f32::MIN, f32::max);
        let wide = points().map(|p| p.x.abs()).fold(0.0, f32::max) * 2.0;
        let high = points().map(|p| p.y).fold(0.0, f32::max);
        assert!(front.abs() < 0.05, "{name}: the nose is {front:.3} m from the front");
        assert!((back - length).abs() < 0.05, "{name}: it ends {back:.3} m back, not {length}");
        assert!((wide - width).abs() < 0.05, "{name}: it's {wide:.3} m wide, not {width}");
        assert!((high - height).abs() < 0.03, "{name}: it's {high:.3} m high, not {height}");
        let mut off = Vec::new();
        for &(x, y) in stations {
            let at = height_at(&skin, zf, x, centre);
            if (at - y).abs() > 0.03 {
                off.push(format!("x {x}: {at:.3} against {y}"));
            }
        }
        assert!(off.is_empty(), "{name}: {off:?}");
    }

    /// Every pillar is at least this thick (from its pane's edge to the next one's) all along.
    fn pillars_are_thick(cabin: &Cabin) {
        for side in [-1.0f32, 1.0] {
            for (i, [a, b]) in cabin.pillars(side).iter().enumerate() {
                let (a, b) = (resample(a, 9), resample(b, 9));
                let thinnest = a.iter().zip(&b).map(|(p, q)| (*p - *q).length()).fold(f32::MAX, f32::min);
                assert!(thinnest >= 0.08, "pillar {i} on side {side} is {thinnest:.3} m thick");
            }
        }
    }

    #[test]
    fn the_hatchback_has_the_outline_of_the_table() {
        let stations = [
            (0.08, 0.70), (1.25, 0.98), (2.05, 1.40), (2.50, 1.452), (3.75, 1.40), (4.10, 0.98), (4.22, 0.75),
        ];
        check("hatchback", HATCH_LAYOUT, &parts(), &HATCH, [4.255, 1.79, 1.452], &stations);
        pillars_are_thick(&HATCH_CABIN);
    }

    #[test]
    fn the_roadster_has_the_outline_of_the_table() {
        let specs = roadster::parts();
        let layout = ROADSTER_LAYOUT;
        check("roadster", layout, &specs, &ROADSTER, [3.915, 1.735, 1.225], &[(0.10, 0.55), (1.55, 0.88), (2.15, 1.20), (3.00, 0.84), (3.50, 0.84)]);
        // the shoulder, out beside the seats where the doors and wings are: the painted body, without the door glass above it
        let skin: Vec<_> = skin(layout, &specs).into_iter().filter(|(_, glass)| !glass).collect();
        for (x, y) in [(0.80, 0.72), (1.90, 0.76), (3.11, 0.86)] {
            let at = height_at(&skin, ROADSTER.zf, x, (0.80, 1.0));
            assert!((at - y).abs() <= 0.03, "the shoulder at x {x} is {at:.3} m, not {y}");
        }
        pillars_are_thick(&ROADSTER_CABIN);
    }

    #[test]
    fn the_coupe_has_the_outline_of_the_table() {
        let stations = [
            (0.07, 0.66), (1.45, 0.95), (2.20, 1.33), (2.60, 1.369), (3.25, 1.30), (3.85, 0.98), (4.40, 0.95),
        ];
        check("coupe", COUPE_LAYOUT, &coupe_parts(), &COUPE, [4.488, 1.757, 1.369], &stations);
        pillars_are_thick(&COUPE_CABIN);
    }
}
