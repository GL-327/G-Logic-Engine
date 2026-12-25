//! Voronoi fracture of convex hulls.

use crate::body::{Body, BodyHandle, Shape};
use crate::hull::{clip_polygon, Hull, Polygon};
use crate::joint::{JointDesc, JointHandle};
use crate::rng::Rng;
use crate::world::{root, World};
use glam::Vec3;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Chunk {
    /// Recentered on its own center of mass.
    pub hull: Hull,
    /// Center of mass in the source hull's local space.
    pub center: Vec3,
    pub volume: f32,
}

/// How `World::split` cracks a body.
#[derive(Clone, Copy, Debug)]
pub struct Cracking {
    /// About how many pieces.
    pub pieces: usize,
    /// Size of the chip knocked out at the hit, m.
    pub chip: f32,
    /// Tensile strength of the material (Pa): how hard the welds across each crack hold.
    pub strength: f32,
    /// Weight of each local axis when splitting (see `voronoi`).
    pub grain: Vec3,
}

/// A part to divide a body into: its shape about its own middle, where that middle is in the body's space,
/// and what it weighs, kg.
#[derive(Clone, Debug)]
pub struct Part {
    pub hull: Hull,
    pub center: Vec3,
    pub mass: f32,
}

/// What `World::divide` leaves: the parts, in the order they were given, and each moved joint's old and new
/// handle.
#[derive(Clone, Debug)]
pub struct Divided {
    pub pieces: Vec<Fragment>,
    pub joints: Vec<(JointHandle, JointHandle)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Fragment {
    pub body: BodyHandle,
    /// Where this piece's origin sat in the original body's local space.
    pub offset: Vec3,
}

/// Seeds for `voronoi`. Half of them cluster around `focus` so pieces near the impact come out smaller.
pub fn scatter_sites(hull: &Hull, focus: Vec3, count: usize, seed: u64) -> Vec<Vec3> {
    let mut rng = Rng::new(seed);
    let size = (hull.max - hull.min).length();
    let mut sites: Vec<Vec3> = Vec::with_capacity(count);
    for attempt in 0..count * 60 {
        if sites.len() == count {
            break;
        }
        let p = if attempt % 2 == 0 {
            focus + rng.unit_vector() * size * 0.4 * rng.f32().powi(2)
        } else {
            hull.min + (hull.max - hull.min) * Vec3::new(rng.f32(), rng.f32(), rng.f32())
        };
        if hull.contains(p) && sites.iter().all(|s| s.distance_squared(p) > 1e-4) {
            sites.push(p);
        }
    }
    sites
}

/// Voronoi cells of `sites` inside `hull`. `grain` weights distance along each local axis: an axis
/// weighted low counts for little, so cells stretch along it and cracks run along it, like wood
/// splitting along its grain. `Vec3::ONE` breaks evenly every way.
pub fn voronoi(hull: &Hull, sites: &[Vec3], grain: Vec3) -> Vec<Chunk> {
    let base = hull.polygons();
    sites
        .iter()
        .enumerate()
        .filter_map(|(i, &site)| {
            let others = sites.iter().enumerate().filter(|&(j, _)| j != i).map(|(_, &s)| s);
            voronoi_cell(&base, site, others, grain)
        })
        .filter(|chunk| chunk.volume >= 1e-6)
        .collect()
}

fn voronoi_cell(base: &[Polygon], site: Vec3, others: impl Iterator<Item = Vec3>, grain: Vec3) -> Option<Chunk> {
    let mut cell = base.to_vec();
    for other in others {
        // with distance weighted per axis the dividing planes are still flat, just tilted
        let n = (grain * (other - site)).normalize_or_zero();
        if n == Vec3::ZERO {
            continue;
        }
        cell = clip_polyhedron(&cell, n, n.dot((site + other) * 0.5));
        if cell.is_empty() {
            return None;
        }
    }
    chunk_from(&cell)
}

/// Cuts a closed convex polyhedron, keeping the `dot(normal, p) <= offset` side and capping the hole.
pub fn clip_polyhedron(polys: &[Polygon], normal: Vec3, offset: f32) -> Vec<Polygon> {
    const EPS: f32 = 1e-5;
    let dists = polys.iter().flat_map(|p| p.points.iter()).map(|p| normal.dot(*p) - offset);
    let (lo, hi) = dists.fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
    if hi <= EPS {
        return polys.to_vec();
    }
    if lo >= -EPS {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(polys.len() + 1);
    let mut cut = Vec::new();
    for poly in polys {
        let clipped = clip_polygon(&poly.points, normal, offset);
        cut.extend(clipped.iter().copied().filter(|p| (normal.dot(*p) - offset).abs() <= EPS * 10.0));
        if clipped.len() >= 3 {
            out.push(Polygon { points: clipped, interior: poly.interior });
        }
    }

    let mut cap: Vec<Vec3> = Vec::with_capacity(cut.len());
    for p in cut {
        if cap.iter().all(|q| q.distance_squared(p) > 1e-8) {
            cap.push(p);
        }
    }
    if cap.len() >= 3 {
        let center = cap.iter().sum::<Vec3>() / cap.len() as f32;
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        cap.sort_by(|a, b| {
            let angle = |p: &Vec3| (*p - center).dot(v).atan2((*p - center).dot(u));
            angle(a).total_cmp(&angle(b))
        });
        out.push(Polygon { points: cap, interior: true });
    }
    out
}

/// The thinnest axis of a plate's bounding box.
fn plate_normal(hull: &Hull) -> Vec3 {
    let size = hull.max - hull.min;
    if size.x <= size.y && size.x <= size.z {
        Vec3::X
    } else if size.y <= size.z {
        Vec3::Y
    } else {
        Vec3::Z
    }
}

/// A plate broken by `shatter_plate`.
pub struct PlateBreak {
    pub chunks: Vec<Chunk>,
    /// Neighboring chunks with no crack between them: the glass joining them is still whole.
    pub joins: Vec<(usize, usize)>,
}

/// One piece of a wedge between two radial cracks.
struct WedgePiece {
    first_band: usize,
    last_band: usize,
    chunk: Option<usize>,
    /// Whether a ring crack separates it from the next piece out, rather than whole glass.
    cracked_outside: bool,
}

/// Brittle plate fracture, like a struck window. `spokes` radial cracks run out from `impact`,
/// each roughly `reach` long, give or take half. Concentric cracks link them only near the hit,
/// where the plate bent most; the innermost one is `first_ring` out. A radial crack that gets
/// past every ring runs on to the edge.
pub fn shatter_plate(hull: &Hull, impact: Vec3, spokes: usize, first_ring: f32, reach: f32, seed: u64) -> PlateBreak {
    let mut rng = Rng::new(seed);
    let normal = plate_normal(hull);
    // put the impact on the plate's mid-plane so every crack runs through the full thickness
    let center = (hull.min + hull.max) * 0.5;
    let impact = impact - normal * normal.dot(impact - center);
    let plate_size = (hull.max - hull.min).length();

    // Smaller shards subdivide progressively instead of pulverizing into slivers in one step.
    let spokes = if plate_size < 0.32 {
        let max_spokes = if plate_size < 0.12 { 4 } else { 6 };
        ((spokes as f32 * (plate_size / 0.32).clamp(0.3, 1.0)).round() as usize).clamp(3, max_spokes)
    } else {
        spokes.max(3)
    };
    let first_ring = if plate_size < 0.32 {
        first_ring.max(plate_size * 0.12).min(plate_size * 0.35)
    } else {
        first_ring
    };
    let step = std::f32::consts::TAU / spokes as f32;
    let start = rng.range(0.0, step);
    let angles: Vec<f32> = (0..spokes).map(|k| start + step * (k as f32 + rng.range(-0.3, 0.3))).collect();
    let lengths: Vec<f32> = (0..spokes).map(|_| reach * rng.range(0.5, 1.5)).collect();
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    let dir = |a: f32| u * a.cos() + v * a.sin();

    // the plate is split into bands at these distances, further apart going out. A band boundary
    // only becomes a cut where there's a ring crack or a radial crack stops.
    let mut radii = vec![first_ring];
    if plate_size >= 0.32 {
        loop {
            let next = radii[radii.len() - 1] * 1.9 * rng.range(0.85, 1.15);
            if next >= plate_size {
                break;
            }
            radii.push(next);
        }
    }
    let band_inside = |band: usize| if band == 0 { 0.0 } else { radii[band - 1] };
    let cracked = |spoke: usize, band: usize| band_inside(band) < lengths[spoke];

    let base = hull.polygons();
    let mut chunks = Vec::new();
    let mut wedges: Vec<Vec<WedgePiece>> = Vec::with_capacity(spokes);
    for k in 0..spokes {
        let next = (k + 1) % spokes;
        let (a0, a1) = (angles[k], angles[next] + if next == 0 { std::f32::consts::TAU } else { 0.0 });
        // the wedge between two spokes: in front of spoke k, behind spoke k+1
        let m0 = normal.cross(dir(a0));
        let m1 = normal.cross(dir(a1));
        let mut wedge = clip_polyhedron(&base, -m0, -m0.dot(impact));
        wedge = clip_polyhedron(&wedge, m1, m1.dot(impact));

        let bisector = dir((a0 + a1) * 0.5);
        let ring_reach = 0.6 * lengths[k].min(lengths[next]);
        let mut pieces = Vec::new();
        let mut inner_cut: Option<(Vec3, f32)> = None;
        let mut first_band = 0;
        for boundary in 0..=radii.len() {
            let at_edge = boundary == radii.len();
            let ring = !at_edge && (boundary == 0 || radii[boundary] < ring_reach);
            let crack_stops = !at_edge
                && (cracked(k, boundary) != cracked(k, boundary + 1) || cracked(next, boundary) != cracked(next, boundary + 1));
            if !(at_edge || ring || crack_stops) {
                continue;
            }

            let mut piece = wedge.clone();
            if let Some((n, d)) = inner_cut {
                piece = clip_polyhedron(&piece, -n, -d);
            }
            inner_cut = None;
            if !at_edge {
                // ring cracks wander a little instead of being perfect chords
                let n = (bisector + m0 * rng.range(-0.08, 0.08)).normalize();
                // real rings are ragged arcs, not one circle round every wedge
                let d = n.dot(impact) + radii[boundary] * rng.range(0.85, 1.15);
                piece = clip_polyhedron(&piece, n, d);
                inner_cut = Some((n, d));
            }
            let chunk = chunk_from(&piece).map(|c| {
                chunks.push(c);
                chunks.len() - 1
            });
            pieces.push(WedgePiece { first_band, last_band: boundary, chunk, cracked_outside: ring });
            first_band = boundary + 1;
        }
        wedges.push(pieces);
    }

    let mut joins = Vec::new();
    for (k, pieces) in wedges.iter().enumerate() {
        for pair in pieces.windows(2) {
            if let (false, Some(a), Some(b)) = (pair[0].cracked_outside, pair[0].chunk, pair[1].chunk) {
                joins.push((a, b));
            }
        }
        // across the spoke shared with the next wedge
        let next = (k + 1) % spokes;
        for p in pieces {
            for q in &wedges[next] {
                let first_shared = p.first_band.max(q.first_band);
                let overlap = first_shared <= p.last_band.min(q.last_band);
                if let (true, Some(a), Some(b)) = (overlap && !cracked(next, first_shared), p.chunk, q.chunk) {
                    joins.push((a, b));
                }
            }
        }
    }
    // Radial cracks fork as they run and secondary cracks cross the bigger shards, so no two
    // panes break alike. Only shards already cracked free all round are cut again, which keeps
    // the whole-glass bookkeeping above right.
    let mut joined = vec![false; chunks.len()];
    for &(a, b) in &joins {
        joined[a] = true;
        joined[b] = true;
    }
    let across = Vec3::ONE - normal.abs();
    let largest_shard = if plate_size < 0.32 { (plate_size * 0.48).max(0.012) } else { (plate_size * 0.12).max(0.05) };
    let mut i = 0;
    while i < chunks.len() && chunks.len() < 220 {
        let chunk = &chunks[i];
        let extent = ((chunk.hull.max - chunk.hull.min) * across).max_element();
        if joined[i] || extent <= largest_shard {
            i += 1;
            continue;
        }
        let outward = ((chunk.center - impact) * across).normalize_or(u);
        let along = if rng.f32() < 0.6 { outward } else { dir(rng.range(0.0, std::f32::consts::TAU)) };
        let cut = normal.cross(along).normalize();
        let offset = cut.dot(chunk.center) + rng.range(-0.15, 0.15) * extent;
        let polygons: Vec<Polygon> = chunk
            .hull
            .polygons()
            .into_iter()
            .map(|p| Polygon { points: p.points.iter().map(|&q| q + chunk.center).collect(), interior: p.interior })
            .collect();
        let halves = (chunk_from(&clip_polyhedron(&polygons, cut, offset)), chunk_from(&clip_polyhedron(&polygons, -cut, -offset)));
        if let (Some(a), Some(b)) = halves {
            chunks[i] = a;
            chunks.push(b);
            joined.push(false);
        } else {
            i += 1;
        }
    }
    PlateBreak { chunks, joins }
}

/// Tempered glass: the whole plate breaks into small, fairly even cubes. Cells are about `cell`
/// across, laid on a jittered grid over the plate's mid-plane so every piece is full thickness.
pub fn dice_plate(hull: &Hull, cell: f32, seed: u64) -> Vec<Chunk> {
    let mut rng = Rng::new(seed);
    let normal = plate_normal(hull);
    let u = if normal == Vec3::X { Vec3::Y } else { Vec3::X };
    let v = normal.cross(u);
    let center = (hull.min + hull.max) * 0.5;
    let half = (hull.max - hull.min) * 0.5;
    let (half_u, half_v) = (half.dot(u).abs(), half.dot(v).abs());
    let columns = (half_u * 2.0 / cell).ceil().max(1.0) as usize;
    let rows = (half_v * 2.0 / cell).ceil().max(1.0) as usize;

    let mut sites = Vec::with_capacity(columns * rows);
    for i in 0..columns {
        for j in 0..rows {
            let a = -half_u + (i as f32 + 0.5 + rng.range(-0.35, 0.35)) * cell;
            let b = -half_v + (j as f32 + 0.5 + rng.range(-0.35, 0.35)) * cell;
            sites.push(center + u * a + v * b);
        }
    }
    // a jittered grid cell is only ever cut by sites a couple of cells away, so skip the rest
    let near = (cell * 2.5).powi(2);
    let base = hull.polygons();
    sites
        .iter()
        .filter_map(|&site| {
            let neighbors = sites.iter().copied().filter(|s| *s != site && s.distance_squared(site) < near);
            voronoi_cell(&base, site, neighbors, Vec3::ONE)
        })
        .collect()
}

/// How far `point` (world space) lies outside a hull body: negative inside, roughly the depth.
fn distance_outside(body: &Body, point: Vec3) -> f32 {
    let Shape::Hull(hull) = &body.shape else { return body.position.distance(point) };
    let local = body.to_local(point);
    hull.faces.iter().map(|f| f.normal.dot(local) - f.offset).fold(f32::MIN, f32::max)
}

/// The solid a closed set of sides makes, about its own middle.
pub fn chunk_from(polys: &[Polygon]) -> Option<Chunk> {
    let hull = Hull::from_polygons(polys)?;
    let props = hull.mass_properties(1.0);
    (props.mass > 1e-8).then(|| Chunk { hull: hull.translated(-props.center), center: props.center, volume: props.mass })
}

impl World {
    /// Shatters a hull body into roughly `pieces` dynamic chunks around `impact` (world space).
    /// Pieces inherit the body's velocity, material and group. Returns nothing if the body can't break.
    pub fn fracture(&mut self, handle: BodyHandle, impact: Vec3, pieces: usize, grain: Vec3, seed: u64) -> Vec<Fragment> {
        let Some(body) = self.body(handle) else { return Vec::new() };
        let Shape::Hull(hull) = &body.shape else { return Vec::new() };
        let sites = scatter_sites(hull, body.to_local(impact), pieces, seed);
        if sites.len() < 2 {
            return Vec::new();
        }
        let chunks = voronoi(hull, &sites, grain);
        self.replace_with_chunks(handle, chunks, |_, _| false)
    }

    /// Glass-style radial shatter of a plate (see `shatter_plate`). Returns the fragments, and the
    /// pairs of them still joined by whole glass.
    ///
    /// If the plate was held in a frame, glass still joined to a piece against the frame stays put,
    /// and so do most loose shards caught against it. A static plate's frame is whatever fixed
    /// things its edges touch; a moving one's is whatever it was jointed to. Pieces that stay are
    /// welded to the frame where they touch it, so a shard that's broken again only keeps the
    /// parts that still reach the frame. Joined pieces that come free are welded together and
    /// fall as one.
    pub fn shatter(
        &mut self,
        handle: BodyHandle,
        impact: Vec3,
        spokes: usize,
        first_ring: f32,
        reach: f32,
        seed: u64,
    ) -> (Vec<Fragment>, Vec<(usize, usize)>) {
        let Some(body) = self.body(handle) else { return Default::default() };
        let Shape::Hull(hull) = &body.shape else { return Default::default() };
        let local_impact = body.to_local(impact);
        let (min, max) = body.aabb();
        let frame: Vec<(BodyHandle, &Body)> = if body.is_dynamic() {
            self.body_joints(handle)
                .iter()
                .filter_map(|&jh| {
                    let j = self.joint(jh)?;
                    let other = if j.a == handle { j.b } else { j.a };
                    Some((other, self.body(other)?))
                })
                .collect()
        } else {
            self.bodies()
                .filter(|&(h, b)| {
                    let (lo, hi) = b.aabb();
                    h != handle && !b.is_dynamic() && lo.cmple(max + 0.01).all() && hi.cmpge(min - 0.01).all()
                })
                .collect()
        };
        let plate_size = (hull.max - hull.min).length();
        let PlateBreak { chunks, joins } = shatter_plate(hull, local_impact, spokes, first_ring, reach, seed);
        // the part of the frame, if any, each piece is up against
        let frame_at: Vec<Option<BodyHandle>> = chunks
            .iter()
            .map(|chunk| {
                let touches = |holder: &Body| {
                    matches!(holder.shape, Shape::Hull(_))
                        && chunk.hull.vertices.iter().any(|&v| distance_outside(holder, body.to_world(chunk.center + v)) < 0.01)
                };
                frame.iter().find(|(_, holder)| touches(holder)).map(|&(h, _)| h)
            })
            .collect();

        let mut group: Vec<usize> = (0..chunks.len()).collect();
        for &(a, b) in &joins {
            let (a, b) = (root(&mut group, a), root(&mut group, b));
            group[a] = b;
        }
        let mut group_size = vec![0; chunks.len()];
        let mut group_in_frame = vec![false; chunks.len()];
        for (i, holder) in frame_at.iter().enumerate() {
            let r = root(&mut group, i);
            group_size[r] += 1;
            group_in_frame[r] |= holder.is_some();
        }

        let mut rng = Rng::new(seed ^ 0x5EED);
        let mut stays = vec![false; chunks.len()];
        for (i, chunk) in chunks.iter().enumerate() {
            let r = root(&mut group, i);
            let loose_shard_caught = group_size[r] == 1 && chunk.center.distance(local_impact) > plate_size * 0.25 && rng.f32() < 0.7;
            stays[i] = group_in_frame[r] && chunk.volume * body.density >= 0.025 && (group_size[r] > 1 || loose_shard_caught);
        }

        let fragments = self.replace_with_chunks(handle, chunks, |_, _| false);
        if fragments.is_empty() {
            return Default::default();
        }
        let weld = |anchor: Vec3| JointDesc::weld(anchor).breakable(2000.0).breakable_torque(20.0);
        // joined pieces are in the same group, so they either both stay or both go
        for &(a, b) in &joins {
            let (fa, fb) = (fragments[a].body, fragments[b].body);
            let anchor = (self.body(fa).unwrap().position + self.body(fb).unwrap().position) * 0.5;
            self.add_joint(fa, fb, weld(anchor));
        }
        for (i, fragment) in fragments.iter().enumerate() {
            if let (true, Some(holder)) = (stays[i], frame_at[i]) {
                let center = self.body(fragment.body).unwrap().position;
                self.add_joint(fragment.body, holder, weld(center));
            }
        }
        (fragments, joins)
    }

    /// Cracks a hull body hit at `impact` (world space) without letting it fall apart (see
    /// `Cracking`). The pieces stay welded across their shared faces and the body's own joints
    /// move to whichever pieces hold them. The chip sits just under the hit and comes away loose.
    ///
    /// Returns each piece and whether it's the chip. Pieces pressed face to face still look like
    /// one solid, so a crack only shows once a load opens it.
    pub fn split(&mut self, handle: BodyHandle, impact: Vec3, cracking: Cracking, seed: u64) -> Vec<(Fragment, bool)> {
        let Cracking { pieces, chip, strength, grain } = cracking;
        let Some(body) = self.body(handle) else { return Vec::new() };
        let Shape::Hull(hull) = &body.shape else { return Vec::new() };
        let mut rng = Rng::new(seed);
        let local_impact = body.to_local(impact);
        let hull_center = (hull.min + hull.max) * 0.5;
        let hit_face = hull.faces.iter().max_by(|a, b| (a.normal.dot(local_impact) - a.offset).total_cmp(&(b.normal.dot(local_impact) - b.offset)));
        let (face_n, face_off, face_center) = hit_face.map_or((Vec3::Z, 0.0, hull_center), |f| {
            let c = f.indices.iter().map(|&i| hull.vertices[i as usize]).sum::<Vec3>() / f.indices.len().max(1) as f32;
            (f.normal, f.offset, c)
        });
        let inward = -face_n;
        let mut origin = local_impact - face_n * (face_n.dot(local_impact) - face_off).max(0.0);
        if !hull.contains(origin + inward * 1e-3) {
            origin = origin.lerp(face_center, 0.65);
        }
        if !hull.contains(origin + inward * 1e-3) {
            origin = face_center;
        }

        let (lo, hi) = hull.vertices.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| {
            let d = inward.dot(v);
            (lo.min(d), hi.max(d))
        });
        let thickness = (hi - lo).max(0.01);
        let chip_depth = chip.min(thickness * 0.45).max(0.005);
        let span = hull.max - hull.min;
        let wedge_axis = if span.y <= span.x && span.y <= span.z {
            Vec3::Y
        } else if span.x <= span.z {
            Vec3::X
        } else {
            Vec3::Z
        };

        let base = hull.polygons();
        let mut chunks = Vec::new();
        let mut has_chip = false;

        if inward.dot(wedge_axis).abs() <= 0.85 {
            // Side impact: fan full-thickness columns around `wedge_axis` so vertical loads bear
            // through solid stone, and carve a localized bevel spall out of the impact sector.
            let out_dir = (-inward - wedge_axis * (-inward).dot(wedge_axis)).normalize_or_zero();
            let side_dir = wedge_axis.cross(out_dir);
            let dir = |a: f32| out_dir * a.cos() + side_dir * a.sin();

            let hub = origin + inward * (thickness * 0.45);
            let r_hub = out_dir.dot(origin - hub).max(0.02);
            let g_lat = (grain.dot(side_dir.abs()) / grain.dot(wedge_axis.abs()).max(0.25)).clamp(0.5, 2.0).sqrt();
            let chip_w = (chip_depth * 1.15 * g_lat).max(0.015);
            let half_a = (chip_w / r_hub).atan().clamp(0.18, 0.45);

            let outer_cols = pieces.saturating_sub(2).clamp(3, 5);
            let rem_span = std::f32::consts::TAU - 2.0 * half_a;
            let outer_step = rem_span / outer_cols as f32;
            let mut angles = Vec::with_capacity(outer_cols + 2);
            angles.push(-half_a);
            angles.push(half_a);
            for k in 1..outer_cols {
                let jitter = rng.range(-0.12, 0.12) * outer_step;
                angles.push(half_a + k as f32 * outer_step + jitter);
            }
            angles.push(std::f32::consts::TAU - half_a);

            let clip_sector = |a0: f32, a1: f32| -> Vec<Polygon> {
                let n0 = -wedge_axis.cross(dir(a0)).normalize_or_zero();
                let n1 = wedge_axis.cross(dir(a1)).normalize_or_zero();
                let mut p = clip_polyhedron(&base, n0, n0.dot(hub));
                p = clip_polyhedron(&p, n1, n1.dot(hub));
                p
            };

            let poly0 = clip_sector(angles[0], angles[1]);
            let chip_h = (chip_depth * 1.1 / g_lat).max(0.012);
            let p_hi = origin + wedge_axis * chip_h;
            let n_hi = (wedge_axis + inward * 0.7).normalize();
            let d_hi = n_hi.dot(p_hi);
            let top_poly = clip_polyhedron(&poly0, -n_hi, -d_hi);
            let rem1 = clip_polyhedron(&poly0, n_hi, d_hi);

            let p_lo = origin - wedge_axis * chip_h;
            let n_lo = (-wedge_axis + inward * 0.7).normalize();
            let d_lo = n_lo.dot(p_lo);
            let bot_poly = clip_polyhedron(&rem1, -n_lo, -d_lo);
            let rem2 = clip_polyhedron(&rem1, n_lo, d_lo);

            let apex = origin + inward * chip_depth;
            let d_back = inward.dot(apex);
            let chip_poly = clip_polyhedron(&rem2, inward, d_back);
            let core_poly = clip_polyhedron(&rem2, -inward, -d_back);

            if let Some(c) = chunk_from(&chip_poly) {
                has_chip = true;
                chunks.push(c);
                for sub in [top_poly, bot_poly, core_poly] {
                    if let Some(sc) = chunk_from(&sub) {
                        chunks.push(sc);
                    }
                }
            } else if let Some(c) = chunk_from(&poly0) {
                chunks.push(c);
            }

            for k in 1..=outer_cols {
                let poly = clip_sector(angles[k], angles[k + 1]);
                if let Some(c) = chunk_from(&poly) {
                    chunks.push(c);
                }
            }
        } else {
            // Face-normal impact on a slab or tile: radial full-thickness wedges around a conical crater.
            let min_edge_dist = hit_face.map_or(f32::MAX, |f| {
                let n = f.indices.len();
                (0..n)
                    .map(|e| {
                        let v0 = hull.vertices[f.indices[e] as usize];
                        let v1 = hull.vertices[f.indices[(e + 1) % n] as usize];
                        face_n.cross(v1 - v0).normalize_or_zero().dot(origin - v0)
                    })
                    .fold(f32::MAX, f32::min)
            });
            if min_edge_dist < chip_depth * 0.5 {
                origin = origin.lerp(face_center, 0.4);
            }
            let apex = origin + inward * chip_depth;
            let g = grain.clamp(Vec3::splat(0.25), Vec3::splat(4.0)).powf(0.5);
            let pull_plane = |qn: Vec3, p0: Vec3| -> (Vec3, f32) {
                let n = (g * qn).normalize_or_zero();
                (n, n.dot(p0))
            };
            let q_inward = (g * inward).normalize_or_zero();
            let qt1 = q_inward.any_orthonormal_vector();
            let qt2 = q_inward.cross(qt1);
            let dir = |a: f32| qt1 * a.cos() + qt2 * a.sin();

            let wedges = pieces.saturating_sub(1).clamp(3, 7);
            let step = std::f32::consts::TAU / wedges as f32;
            let start = rng.range(0.0, std::f32::consts::TAU);
            let slope = 1.05;

            let mut bevels = Vec::with_capacity(wedges);
            let mut chip_polys = base.clone();
            for k in 0..wedges {
                let mid = dir(start + (k as f32 + 0.5) * step);
                let qbn = (q_inward + mid * slope).normalize();
                let (bn, bd) = pull_plane(qbn, apex);
                if bn != Vec3::ZERO {
                    chip_polys = clip_polyhedron(&chip_polys, bn, bd);
                }
                bevels.push((bn, bd));
            }
            if let Some(c) = (!chip_polys.is_empty()).then(|| chunk_from(&chip_polys)).flatten() {
                has_chip = true;
                chunks.push(c);
            }
            for (k, &(bn, bd)) in bevels.iter().enumerate() {
                let qm0 = -q_inward.cross(dir(start + k as f32 * step));
                let qm1 = q_inward.cross(dir(start + (k + 1) as f32 * step));
                let (n0, d0) = pull_plane(qm0, origin);
                let (n1, d1) = pull_plane(qm1, origin);
                let mut poly = clip_polyhedron(&base, n0, d0);
                poly = clip_polyhedron(&poly, n1, d1);
                if has_chip && bn != Vec3::ZERO {
                    poly = clip_polyhedron(&poly, -bn, -bd);
                }
                if let Some(c) = chunk_from(&poly) {
                    chunks.push(c);
                }
            }
        }
        if chunks.len() < 2 {
            return Vec::new();
        }
        let is_chip = |piece: usize| has_chip && piece == 0;

        let mut faces = Vec::new();
        for (a, ca) in chunks.iter().enumerate() {
            if is_chip(a) {
                continue;
            }
            for (b, cb) in chunks.iter().enumerate().skip(a + 1) {
                if is_chip(b) {
                    continue;
                }
                let mut best: Option<(f32, Vec3, Vec3)> = None;
                for fa in &ca.hull.faces {
                    let da = fa.offset + fa.normal.dot(ca.center);
                    for fb in &cb.hull.faces {
                        if fa.normal.dot(fb.normal) > -0.995 {
                            continue;
                        }
                        let db = fb.offset + fb.normal.dot(cb.center);
                        if (da + db).abs() > 1e-3 {
                            continue;
                        }
                        let mut poly: Vec<Vec3> = fa.indices.iter().map(|&i| ca.hull.vertices[i as usize] + ca.center).collect();
                        let m = fb.indices.len();
                        for e in 0..m {
                            let v0 = cb.hull.vertices[fb.indices[e] as usize] + cb.center;
                            let v1 = cb.hull.vertices[fb.indices[(e + 1) % m] as usize] + cb.center;
                            let edge_n = (v1 - v0).cross(fb.normal).normalize_or_zero();
                            if edge_n != Vec3::ZERO {
                                poly = clip_polygon(&poly, edge_n, edge_n.dot(v0));
                                if poly.len() < 3 {
                                    break;
                                }
                            }
                        }
                        if poly.len() >= 3 {
                            let (area, center) = crate::world::polygon_area(poly.iter().copied());
                            if area > 1e-5 && best.is_none_or(|(prev, _, _)| area > prev) {
                                best = Some((area, center, fa.normal));
                            }
                        }
                    }
                }
                if let Some((area, center, n)) = best {
                    faces.push((a, b, area, center, n));
                }
            }
        }

        let original = body.clone();
        let settled = !original.is_dynamic() || original.is_sleeping();
        let held = self.body_joints(handle).to_vec();
        let removed_joints: Vec<crate::Joint> = held.into_iter().filter_map(|h| self.remove_joint(h)).collect();
        let settled_age = removed_joints.iter().map(|j| j.age).fold(if settled { 0.3 } else { 0.0 }, f32::max);
        let fragments = self.replace_with_chunks(handle, chunks, |_, _| !original.is_dynamic());
        if fragments.is_empty() {
            return Vec::new();
        }
        // a stone cracked where it lies in a building at rest stays pressed into its place, and awake it would wake the
        // whole building it's bonded back into (see `rebond`). The chip flies
        if original.is_dynamic() && original.is_sleeping() {
            for (_, fragment) in fragments.iter().enumerate().filter(|&(p, _)| !is_chip(p)) {
                self.body_mut(fragment.body).unwrap().sleep();
            }
        }

        // Weld internal crack faces with internal collision off; breaking re-enables contact.
        for (a, b, area, center, n) in faces {
            let width = area.sqrt();
            let anchor = original.to_world(center);
            let normal = original.rotation * n;
            let joint = JointDesc::weld(anchor)
                .breakable(strength * area)
                .breakable_torque(strength * area * width / 6.0)
                .bearing(normal, width);
            if let Some(jh) = self.add_joint(fragments[a].body, fragments[b].body, joint) {
                if let Some(j) = self.joint_mut(jh) {
                    j.age = settled_age;
                }
            }
        }
        self.transfer_joints(handle, &original, removed_joints, &fragments, |p| !is_chip(p), true);
        fragments.into_iter().enumerate().map(|(p, f)| (f, is_chip(p))).collect()
    }

    /// Cuts a hull along a world-space plane, keeping each joint on the piece that holds its anchor.
    pub fn slice(&mut self, handle: BodyHandle, point: Vec3, normal: Vec3) -> Option<Vec<BodyHandle>> {
        const MIN_SIZE: f32 = 1e-6;
        let body = self.body(handle)?;
        let Shape::Hull(hull) = &body.shape else { return None };
        let normal = body.rotation.inverse() * normal.try_normalize()?;
        let offset = normal.dot(body.to_local(point));
        let (lo, hi) = hull.vertices.iter().map(|&v| normal.dot(v)).fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
        if !offset.is_finite() || offset - lo < MIN_SIZE || hi - offset < MIN_SIZE {
            return None;
        }
        let polys = hull.polygons();
        let a = chunk_from(&clip_polyhedron(&polys, normal, offset)).filter(|chunk| chunk.volume >= MIN_SIZE)?;
        let b = chunk_from(&clip_polyhedron(&polys, -normal, -offset)).filter(|chunk| chunk.volume >= MIN_SIZE)?;

        let original = body.clone();
        let held = self.body_joints(handle).to_vec();
        let joints = held.into_iter().filter_map(|h| self.remove_joint(h)).collect();
        let fragments = self.replace_with_chunks(handle, vec![a, b], |_, _| !original.is_dynamic());
        self.transfer_joints(handle, &original, joints, &fragments, |_| true, false);
        Some(fragments.into_iter().map(|f| f.body).collect())
    }

    /// Cleanly cleaves a hull body along 1..=3 natural fracture planes driven by `grain` (bricks snap
    /// across their length, timber splits along its grain, bedded stone and slate split into slabs).
    /// Surviving halves keep any mortar or frame joints that sit on their faces.
    pub fn cleave(&mut self, handle: BodyHandle, impact: Vec3, cuts: usize, grain: Vec3, seed: u64) -> Vec<Fragment> {
        let Some(body) = self.body(handle) else { return Vec::new() };
        let Shape::Hull(hull) = &body.shape else { return Vec::new() };
        let local_impact = body.to_local(impact);
        let mut rng = Rng::new(seed);

        let mut polys: Vec<Vec<Polygon>> = vec![hull.polygons()];
        for cut in 0..cuts.clamp(1, 3) {
            let target = (0..polys.len())
                .min_by(|&a, &b| {
                    let center = |p: &[Polygon]| -> Vec3 {
                        let (mut sum, mut n) = (Vec3::ZERO, 0usize);
                        for poly in p {
                            for &v in &poly.points {
                                sum += v;
                                n += 1;
                            }
                        }
                        if n > 0 { sum / n as f32 } else { Vec3::ZERO }
                    };
                    center(&polys[a]).distance_squared(local_impact).total_cmp(&center(&polys[b]).distance_squared(local_impact))
                })
                .unwrap_or(0);
            let chosen = &polys[target];
            let (c_min, c_max) = chosen
                .iter()
                .flat_map(|p| p.points.iter())
                .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            let span = c_max - c_min;
            let mid = (c_min + c_max) * 0.5;

            let mut n = if grain.min_element() == grain.max_element() {
                (span * rng.unit_vector()).normalize_or(Vec3::X)
            } else {
                (grain * rng.unit_vector()).normalize_or(Vec3::X)
            };
            // Thin plates (slate panels, panes) snap through their thickness rather than peeling.
            if span.min_element() < span.max_element() * 0.15 {
                let thin = if span.x <= span.y && span.x <= span.z {
                    Vec3::X
                } else if span.y <= span.z {
                    Vec3::Y
                } else {
                    Vec3::Z
                };
                n = (n - thin * n.dot(thin)).normalize_or(if thin == Vec3::X { Vec3::Y } else { Vec3::X });
            }

            let cut_pt = local_impact.lerp(mid, if cut == 0 { 0.35 } else { 0.65 });
            let offset = n.dot(cut_pt);
            let a = clip_polyhedron(chosen, n, offset);
            let b = clip_polyhedron(chosen, -n, -offset);
            if chunk_from(&a).is_some() && chunk_from(&b).is_some() {
                polys[target] = a;
                polys.push(b);
            }
        }

        let chunks: Vec<Chunk> = polys.iter().filter_map(|p| chunk_from(p)).collect();
        if chunks.len() < 2 {
            return Vec::new();
        }
        let original = body.clone();
        let held = self.body_joints(handle).to_vec();
        let removed_joints: Vec<crate::Joint> = held.into_iter().filter_map(|h| self.remove_joint(h)).collect();
        let fragments = self.replace_with_chunks(handle, chunks, |_, _| !original.is_dynamic());
        if fragments.is_empty() {
            return Vec::new();
        }
        self.transfer_joints(handle, &original, removed_joints, &fragments, |_| true, true);
        fragments
    }

    fn transfer_joints(
        &mut self,
        old_handle: BodyHandle,
        original: &Body,
        removed_joints: Vec<crate::Joint>,
        fragments: &[Fragment],
        keep: impl Fn(usize) -> bool,
        split_bearings: bool,
    ) {
        let kept_indices: Vec<usize> = (0..fragments.len()).filter(|&p| keep(p)).collect();
        if kept_indices.is_empty() {
            return;
        }
        for mut joint in removed_joints {
            let handle_is_a = joint.a == old_handle;
            let other = if handle_is_a { joint.b } else { joint.a };
            let Some(other_body) = self.body(other).cloned() else { continue };

            if let (true, Some((local_n, orig_width)), Shape::Hull(other_hull)) = (split_bearings, joint.bearing(), &other_body.shape) {
                let outward_n = if handle_is_a {
                    original.rotation * local_n
                } else {
                    -(other_body.rotation * local_n)
                };
                let other_face = other_hull
                    .faces
                    .iter()
                    .filter(|f| (other_body.rotation * f.normal).dot(-outward_n) > 0.95)
                    .max_by(|a, b| (other_body.rotation * a.normal).dot(-outward_n).total_cmp(&(other_body.rotation * b.normal).dot(-outward_n)));

                if let Some(other_face) = other_face {
                    let n_other = other_body.rotation * other_face.normal;
                    let other_pts: Vec<Vec3> = other_face.indices.iter().map(|&i| other_body.to_world(other_hull.vertices[i as usize])).collect();
                    let other_center = other_pts.iter().sum::<Vec3>() / other_pts.len().max(1) as f32;
                    let u = outward_n.any_orthonormal_vector();
                    let v = outward_n.cross(u);

                    let mut matches = Vec::new();
                    let mut total_area = 0.0f32;
                    for &p in &kept_indices {
                        let Some(frag_body) = self.body(fragments[p].body) else { continue };
                        let Shape::Hull(frag_hull) = &frag_body.shape else { continue };
                        let Some(frag_face) = frag_hull.faces.iter().find(|f| (frag_body.rotation * f.normal).dot(outward_n) > 0.95) else {
                            continue;
                        };
                        let mut poly: Vec<Vec3> = frag_face.indices.iter().map(|&i| frag_body.to_world(frag_hull.vertices[i as usize])).collect();
                        let frag_center = poly.iter().sum::<Vec3>() / poly.len().max(1) as f32;
                        if (frag_center - other_center).dot(outward_n).abs() > 0.015 {
                            continue;
                        }
                        for k in 0..other_pts.len() {
                            let v0 = other_pts[k];
                            let v1 = other_pts[(k + 1) % other_pts.len()];
                            let side = (v1 - v0).cross(n_other).normalize_or_zero();
                            if side != Vec3::ZERO {
                                poly = clip_polygon(&poly, side, side.dot(v0));
                            }
                            if poly.len() < 3 {
                                break;
                            }
                        }
                        if poly.len() < 3 {
                            continue;
                        }
                        let (area, center) = crate::world::polygon_area(poly.iter().copied());
                        if area > 1e-4 {
                            let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                            for &pt in &poly {
                                u0 = u0.min(pt.dot(u));
                                u1 = u1.max(pt.dot(u));
                                v0 = v0.min(pt.dot(v));
                                v1 = v1.max(pt.dot(v));
                            }
                            let lo = orig_width.clamp(0.0, 0.02);
                            let patch_width = (u1 - u0).min(v1 - v0).clamp(lo, orig_width.max(lo));
                            total_area += area;
                            matches.push((p, area, center, patch_width));
                        }
                    }

                    if !matches.is_empty() && total_area > 0.0 {
                        let age = joint.age;
                        let bent = joint.bent;
                        for (p, area, center, patch_width) in matches {
                            let share = area / total_area;
                            let mut desc = joint.desc;
                            desc.anchor = center;
                            if desc.break_force.is_finite() {
                                desc.break_force = joint.break_force * share;
                            }
                            if desc.break_torque.is_finite() {
                                desc.break_torque = joint.break_torque * share;
                            }
                            desc = desc.bearing(if handle_is_a { outward_n } else { -outward_n }, patch_width);
                            let piece = fragments[p].body;
                            let added = if handle_is_a { self.add_joint(piece, other, desc) } else { self.add_joint(other, piece, desc) };
                            if let Some(jh) = added {
                                if let Some(j) = self.joint_mut(jh) {
                                    j.age = age;
                                    j.bent = bent;
                                }
                            }
                        }
                        continue;
                    }
                }
            }

            let anchor = if handle_is_a { original.to_world(joint.local_a) } else { original.to_world(joint.local_b) };
            let holder = kept_indices.iter().copied().min_by(|&p, &q| {
                let outside = |idx: usize| self.body(fragments[idx].body).map_or(f32::MAX, |b| distance_outside(b, anchor));
                outside(p).total_cmp(&outside(q))
            });
            if let Some(p) = holder {
                let piece = fragments[p].body;
                let local = self.body(piece).unwrap().to_local(anchor);
                if handle_is_a {
                    joint.a = piece;
                    joint.local_a = local;
                } else {
                    joint.b = piece;
                    joint.local_b = local;
                }
                self.insert_joint(joint);
            }
        }
    }

    /// Swaps a body for the parts it has come into, wherever the lines between them ran. Each of its joints
    /// goes to the part `holder` says has its anchor (in the body's space) and carries on exactly as it
    /// was, rest pose and limits included, which re-adding it from its description wouldn't do once the
    /// bodies have moved.
    pub fn divide(&mut self, handle: BodyHandle, parts: Vec<Part>, holder: impl Fn(Vec3) -> usize) -> Option<Divided> {
        let held = self.body_joints(handle).to_vec();
        self.body(handle)?;
        let joints: Vec<(JointHandle, crate::Joint)> = held.into_iter().filter_map(|h| Some((h, self.remove_joint(h)?))).collect();
        let original = self.replace_body(handle)?;
        let centers: Vec<Vec3> = parts.iter().map(|p| p.center).collect();
        let pieces: Vec<Fragment> = parts
            .into_iter()
            .map(|part| {
                let at = original.to_world(part.center);
                let density = part.mass / part.hull.volume().max(1e-9);
                let mut piece = Body::new_dynamic(Shape::Hull(Arc::new(part.hull)), density).with_position(at).with_rotation(original.rotation);
                (piece.linear_velocity, piece.angular_velocity) = (original.velocity_at(at), original.angular_velocity);
                (piece.friction, piece.restitution) = (original.friction, original.restitution);
                (piece.linear_damping, piece.angular_damping) = (original.linear_damping, original.angular_damping);
                (piece.collision_group, piece.user_data) = (original.collision_group, original.user_data);
                (piece.give, piece.collides_in_group, piece.framing) = (original.give, original.collides_in_group, original.framing);
                if original.bottom_contacts_only {
                    piece = piece.with_bottom_contacts_only();
                }
                Fragment { body: self.add_body(piece), offset: part.center }
            })
            .collect();
        let moved = joints
            .into_iter()
            .map(|(old, mut joint)| {
                // the parts keep the body's rotation, so only the anchor moves in their space
                let local = if joint.a == handle { joint.local_a } else { joint.local_b };
                let part = holder(local).min(pieces.len() - 1);
                let (piece, local) = (pieces[part].body, local - centers[part]);
                if joint.a == handle {
                    (joint.a, joint.local_a) = (piece, local);
                } else {
                    (joint.b, joint.local_b) = (piece, local);
                }
                (old, self.insert_joint(joint))
            })
            .collect();
        Some(Divided { pieces, joints: moved })
    }

    /// Tempered-glass break: the whole plate turns into `cell`-sized cubes and nothing stays in the frame.
    pub fn dice(&mut self, handle: BodyHandle, cell: f32, seed: u64) -> Vec<Fragment> {
        let Some(body) = self.body(handle) else { return Vec::new() };
        let Shape::Hull(hull) = &body.shape else { return Vec::new() };
        let chunks = dice_plate(hull, cell, seed);
        self.replace_with_chunks(handle, chunks, |_, _| false)
    }

    /// Removes `handle` and adds one body per chunk. `stays_static` picks chunks that keep the
    /// original body's anchoring instead of falling.
    pub fn replace_with_chunks(
        &mut self,
        handle: BodyHandle,
        chunks: Vec<Chunk>,
        mut stays_static: impl FnMut(usize, &Chunk) -> bool,
    ) -> Vec<Fragment> {
        if chunks.len() < 2 || self.body(handle).is_none() {
            return Vec::new();
        }
        let original = self.replace_body(handle).expect("checked above");
        chunks
            .into_iter()
            .enumerate()
            .map(|(i, chunk)| {
                let center = original.to_world(chunk.center);
                let anchored = stays_static(i, &chunk);
                let shape = Shape::Hull(Arc::new(chunk.hull));
                let mut piece = if anchored {
                    Body::new_static(shape).with_density(original.density)
                } else {
                    Body::new_dynamic(shape, original.density)
                }
                .with_position(center)
                .with_rotation(original.rotation);
                if original.is_dynamic() && !anchored {
                    piece.linear_velocity = original.velocity_at(center);
                    piece.angular_velocity = original.angular_velocity;
                }
                piece.friction = original.friction;
                piece.restitution = original.restitution;
                piece.collision_group = original.collision_group;
                (piece.give, piece.collides_in_group, piece.framing) = (original.give, original.collides_in_group, original.framing);
                piece.user_data = original.user_data;
                Fragment { body: self.add_body(piece), offset: chunk.center }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_keeps_the_joint_on_the_half_that_holds_its_anchor() {
        let mut world = World::new();
        let support = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(1.0, 0.5, 1.0))));
        let at = Vec3::Y;
        let block = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(1.0, 0.5, 1.0)), 1000.0).with_position(at));
        let limits = (-0.2, 0.4);
        let desc = JointDesc::hinge(Vec3::new(0.5, 0.5, 0.0), Vec3::Y)
            .limits(limits.0, limits.1)
            .bearing(Vec3::Y, 1.0)
            .breakable(1000.0);
        let old = world.add_joint(support, block, desc).unwrap();
        let before = world.joint(old).unwrap().clone();
        let turn = glam::Quat::from_rotation_y(0.12);
        let original = world.body_mut(block).unwrap();
        original.rotation = turn;
        original.sleep();
        let anchor = original.to_world(before.local_b);
        let mass = original.mass();

        let pieces = world.slice(block, at, turn * Vec3::X * 3.0).unwrap();
        assert_eq!(pieces.len(), 2);
        assert!(world.body(block).is_none());
        assert!(world.joint(old).is_none());
        assert!(world.take_broken_joints().is_empty());
        let (left, right) = (world.body(pieces[0]).unwrap(), world.body(pieces[1]).unwrap());
        assert!(!left.is_sleeping() && !right.is_sleeping());
        assert!((left.mass() + right.mass() - mass).abs() < 0.01);
        assert!(((right.position - at).dot(turn * Vec3::X) - 0.5).abs() < 1e-5);
        assert!(world.body_joints(pieces[0]).is_empty());
        assert_eq!(world.body_joints(pieces[1]).len(), 1);
        let joint = world.joint(world.body_joints(pieces[1])[0]).unwrap();
        assert_eq!((joint.a, joint.b), (support, pieces[1]));
        assert_eq!(joint.rest_turn(), before.rest_turn());
        assert_eq!(joint.limits, Some(limits));
        assert_eq!(joint.break_force, before.break_force);
        assert_eq!(joint.local_a, before.local_a);
        assert!(right.to_world(joint.local_b).abs_diff_eq(anchor, 1e-5));
    }

    #[test]
    fn slice_rejects_misses_and_keeps_static_pieces_fixed() {
        let mut world = World::new();
        let block = world.add_body(Body::new_static(Shape::cuboid(Vec3::ONE)));
        let ball = world.add_body(Body::new_static(Shape::sphere(1.0)));
        assert!(world.slice(ball, Vec3::ZERO, Vec3::X).is_none());
        assert!(world.slice(block, Vec3::ZERO, Vec3::ZERO).is_none());
        assert!(world.slice(block, Vec3::X, Vec3::X).is_none());
        assert!(world.slice(block, Vec3::X * 2.0, Vec3::X).is_none());
        assert!(world.slice(block, Vec3::X * (1.0 - 5e-7), Vec3::X).is_none());
        let pieces = world.slice(block, Vec3::ZERO, Vec3::X).unwrap();
        assert_eq!(pieces.len(), 2);
        assert!(pieces.iter().all(|&h| world.body(h).unwrap().kind == crate::BodyKind::Static));
    }

    #[test]
    fn dividing_keeps_joints_where_they_were() {
        let mut world = World::new();
        let hip = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.1))));
        let leg = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.06, 0.4, 0.06)), 1000.0).with_position(Vec3::Y * -0.5));
        world.add_joint(hip, leg, JointDesc::ball(Vec3::Y * -0.1));
        let part = |half: f32, y: f32, mass: f32| Part { hull: Hull::cuboid(Vec3::new(0.06, half, 0.06)), center: Vec3::Y * y, mass };
        let cut = world.divide(leg, vec![part(0.15, -0.25, 4.0), part(0.25, 0.15, 7.0)], |p| (p.y > -0.1) as usize).unwrap();
        assert_eq!(cut.joints.len(), 1);
        assert!((world.body(cut.pieces[0].body).unwrap().mass() - 4.0).abs() < 0.01);
        let joint = world.joint(cut.joints[0].1).unwrap();
        // the joint went to the upper half, and its anchor didn't move
        assert_eq!(joint.b, cut.pieces[1].body);
        let anchor = world.body(joint.b).unwrap().to_world(joint.local_b);
        assert!(anchor.distance(Vec3::Y * -0.1) < 1e-5);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        // the lower half falls away, the upper one hangs on
        assert!(world.body(cut.pieces[0].body).unwrap().position.y < -1.5);
        assert!(world.body(cut.pieces[1].body).unwrap().position.y > -0.5);
    }

    #[test]
    fn pieces_conserve_volume() {
        let hull = Hull::cuboid(Vec3::new(1.0, 0.5, 2.0));
        let sites = scatter_sites(&hull, Vec3::new(1.0, 0.0, 0.0), 12, 7);
        assert!(sites.len() >= 10);
        let chunks = voronoi(&hull, &sites, Vec3::ONE);
        assert_eq!(chunks.len(), sites.len());
        let total: f32 = chunks.iter().map(|c| c.volume).sum();
        assert!((total - hull.volume()).abs() < 1e-3 * hull.volume(), "{total} vs {}", hull.volume());
        assert!(chunks.iter().all(|c| c.hull.faces.iter().any(|f| f.interior)));
    }

    #[test]
    fn window_shatters_radially() {
        let pane = Hull::cuboid(Vec3::new(0.6, 0.4, 0.003));
        // a hard hit: every crack runs to the edge, so nothing is left joined
        let PlateBreak { chunks, joins } = shatter_plate(&pane, Vec3::new(0.1, -0.05, 0.003), 10, 0.06, 5.0, 9);
        assert!(chunks.len() >= 30, "only {} shards", chunks.len());
        assert!(joins.is_empty());
        let total: f32 = chunks.iter().map(|c| c.volume).sum();
        assert!((total - pane.volume()).abs() < 1e-3 * pane.volume());
        // shards near the impact are small, outer ones big
        let near = chunks.iter().filter(|c| c.center.distance(Vec3::new(0.1, -0.05, 0.0)) < 0.05).map(|c| c.volume).fold(0.0, f32::max);
        let largest = chunks.iter().map(|c| c.volume).fold(0.0, f32::max);
        assert!(near < largest * 0.2);
    }

    #[test]
    fn short_cracks_leave_the_rest_whole() {
        let pane = Hull::cuboid(Vec3::new(0.6, 0.4, 0.003));
        let impact = Vec3::new(0.1, -0.05, 0.0);
        let PlateBreak { chunks, joins } = shatter_plate(&pane, impact, 12, 0.02, 0.15, 4);
        let total: f32 = chunks.iter().map(|c| c.volume).sum();
        assert!((total - pane.volume()).abs() < 1e-3 * pane.volume());
        assert!(!joins.is_empty());
        // the crushed middle is cracked all round, and whole glass only starts past the shortest crack
        for &(a, b) in &joins {
            for c in [a, b] {
                assert!(chunks[c].center.distance(impact) > 0.02, "joined piece {c} inside the first ring");
            }
        }
        // far fewer pieces than a full shatter of the same plate
        let full = shatter_plate(&pane, impact, 12, 0.02, 5.0, 4).chunks.len();
        assert!(chunks.len() < full, "{} vs {full}", chunks.len());
    }

    #[test]
    fn tempered_pane_dices_evenly() {
        let pane = Hull::cuboid(Vec3::new(0.5, 0.4, 0.003));
        let chunks = dice_plate(&pane, 0.05, 3);
        assert!(chunks.len() >= 60, "only {} dice", chunks.len());
        let total: f32 = chunks.iter().map(|c| c.volume).sum();
        assert!((total - pane.volume()).abs() < 1e-3 * pane.volume(), "{total} vs {}", pane.volume());
        // every die goes through the full thickness and none is much bigger than a cell
        assert!(chunks.iter().all(|c| (c.hull.max.z - c.hull.min.z - 0.006).abs() < 1e-4));
        assert!(chunks.iter().all(|c| c.hull.max.x - c.hull.min.x < 0.05 * 2.2));
    }

    #[test]
    fn world_fracture_replaces_body() {
        let mut world = World::new();
        let wall = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(2.0, 1.0, 0.2))));
        let fragments = world.fracture(wall, Vec3::new(0.0, 0.0, 0.2), 8, Vec3::ONE, 1);
        assert!(fragments.len() >= 4);
        assert!(world.body(wall).is_none());
        assert_eq!(world.body_count(), fragments.len());
    }

    #[test]
    fn split_brick_holds_together_but_drops_its_chip() {
        // a brick mortared between two fixed blocks, hit near its top front edge
        let mut world = World::new();
        let left = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.1))).with_position(Vec3::new(-0.21, 1.0, 0.0)));
        let right = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.1))).with_position(Vec3::new(0.21, 1.0, 0.0)));
        let brick = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.1075, 0.0325, 0.05)), 1900.0).with_position(Vec3::Y));
        world.add_joint(left, brick, JointDesc::weld(Vec3::new(-0.11, 1.0, 0.0)).breakable(1000.0).breakable_torque(10.0));
        world.add_joint(brick, right, JointDesc::weld(Vec3::new(0.11, 1.0, 0.0)).breakable(1000.0).breakable_torque(10.0));
        let volume = 0.215 * 0.065 * 0.1;

        let cracking = Cracking { pieces: 6, chip: 0.02, strength: 2.0e6, grain: Vec3::ONE };
        let pieces = world.split(brick, Vec3::new(0.02, 1.03, 0.05), cracking, 3);
        assert!(pieces.len() >= 4, "only {} pieces", pieces.len());
        assert_eq!(pieces.iter().filter(|(_, chip)| *chip).count(), 1);
        let total: f32 = pieces.iter().map(|(f, _)| world.body(f.body).unwrap().mass() / 1900.0).sum();
        assert!((total - volume).abs() < volume * 0.01, "volume {total} vs {volume}");

        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        for (fragment, chip) in &pieces {
            let drop = 1.0 - world.body(fragment.body).unwrap().position.y;
            if *chip {
                assert!(drop > 0.5, "the chip only fell {drop} m");
            } else {
                assert!(drop.abs() < 0.03, "a piece of the brick sagged {drop} m");
            }
        }
    }

    #[test]
    fn shards_only_stay_where_they_reach_the_frame() {
        // a flat leftover shard held along one edge only, as one left in a frame after a first
        // break: broken again, only the pieces along that edge can stay
        let mut world = World::new();
        let bar = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.025, 0.04, 0.2))).with_position(Vec3::new(-0.325, 1.0, 0.0)));
        let shard = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.3, 0.003, 0.2))).with_position(Vec3::Y).with_density(2500.0));
        let (pieces, _) = world.shatter(shard, Vec3::new(0.05, 1.003, 0.02), 8, 0.02, 5.0, 6);
        assert!(pieces.len() > 4);
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let mut held = 0;
        for f in &pieces {
            let body = world.body(f.body).unwrap();
            if body.position.y < 0.99 {
                continue;
            }
            held += 1;
            let Shape::Hull(hull) = &body.shape else { unreachable!() };
            let touches = hull.vertices.iter().any(|&v| distance_outside(world.body(bar).unwrap(), body.to_world(v)) < 0.01);
            assert!(touches, "a piece at {} hangs in the air", body.position);
        }
        assert!(held > 0, "nothing stayed in the frame");
    }

    #[test]
    fn cracked_stone_still_carries_its_load() {
        // the bottom stone of a 4 m pier, cracked by a knock but not broken, under all the stone
        // above it, everything awake
        let mut world = World::new();
        world.add_body(Body::new_static(Shape::Plane));
        let mortar = |y: f32| {
            let mut joint = JointDesc::ball(Vec3::Y * y).breakable(0.08e6 * 0.25).bearing(Vec3::Y, 0.5).breakable_gap(0.004);
            joint.collide_connected = true;
            joint
        };
        let mut stones = Vec::new();
        for k in 0..16 {
            let stone = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.25, 0.125, 0.25)), 2300.0).with_position(Vec3::Y * (0.125 + 0.25 * k as f32)));
            if let Some(&below) = stones.last() {
                world.add_joint(below, stone, mortar(0.25 * k as f32));
            }
            stones.push(stone);
        }
        let cracking = Cracking { pieces: 6, chip: 0.04, strength: 3.0e6, grain: Vec3::new(1.0, 4.0, 1.0) };
        let pieces = world.split(stones[0], Vec3::new(0.0, 0.125, 0.25), cracking, 11);
        assert!(pieces.len() >= 4);
        for _ in 0..300 {
            world.step(1.0 / 60.0);
        }
        let top = world.body(stones[15]).unwrap().position.y;
        let broken = world.take_broken_joints().len();
        assert!(top > 3.8, "the pier came down to {top} m, {broken} joints broke");
    }

    #[test]
    fn grain_makes_long_splinters() {
        // a 1 m plank, 10 x 4 cm: along the grain the pieces come out long and thin
        let plank = Hull::cuboid(Vec3::new(0.5, 0.05, 0.02));
        let sites = scatter_sites(&plank, Vec3::ZERO, 10, 5);
        let elongation = |grain: Vec3| {
            let chunks = voronoi(&plank, &sites, grain);
            chunks.iter().map(|c| (c.hull.max.x - c.hull.min.x) / (c.hull.max.y - c.hull.min.y)).sum::<f32>() / chunks.len() as f32
        };
        let even = elongation(Vec3::ONE);
        let along = elongation(Vec3::new(1.0 / 25.0, 1.0, 1.0));
        assert!(along > even * 2.0, "with the grain {along}, without {even}");
    }

    #[test]
    fn no_two_panes_break_alike() {
        let pane = Hull::cuboid(Vec3::new(0.6, 0.45, 0.003));
        let impact = Vec3::new(0.1, 0.05, 0.003);
        let shards = |seed: u64| {
            let mut volumes: Vec<f32> = shatter_plate(&pane, impact, 14, 0.02, 5.0, seed).chunks.iter().map(|c| c.volume).collect();
            volumes.sort_by(f32::total_cmp);
            volumes
        };
        let (first, second) = (shards(1), shards(2));
        assert!(first.len() >= 60, "only {} shards", first.len());
        assert_ne!(first, second);
    }

    #[test]
    fn cleave_snaps_brick_across_and_keeps_end_mortar() {
        let mut world = World::new();
        let left = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.1))).with_position(Vec3::new(-0.2125, 1.0, 0.0)));
        let right = world.add_body(Body::new_static(Shape::cuboid(Vec3::splat(0.1))).with_position(Vec3::new(0.2125, 1.0, 0.0)));
        let brick = world.add_body(Body::new_dynamic(Shape::cuboid(Vec3::new(0.1125, 0.0375, 0.05125)), 1900.0).with_position(Vec3::Y));
        let mortar = |x: f32| {
            let mut j = JointDesc::ball(Vec3::new(x, 1.0, 0.0)).breakable(0.18e6 * 0.065 * 0.1).bearing(Vec3::X, 0.065);
            j.collide_connected = true;
            j
        };
        world.add_joint(left, brick, mortar(-0.1125));
        world.add_joint(brick, right, mortar(0.1125));
        let volume = 0.225 * 0.075 * 0.1025;

        let pieces = world.cleave(brick, Vec3::new(0.0, 1.0, 0.05), 1, Vec3::new(1.0, 0.05, 0.05), 7);
        assert_eq!(pieces.len(), 2);
        let total: f32 = pieces.iter().map(|f| world.body(f.body).unwrap().mass() / 1900.0).sum();
        assert!((total - volume).abs() < volume * 0.01, "volume {total} vs {volume}");
        assert_eq!(world.joints().count(), 2, "end mortar joints should follow their halves");
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        for f in &pieces {
            assert!(world.body(f.body).unwrap().position.y > 0.9, "cleaved half dropped its end mortar");
        }
    }

    #[test]
    fn small_shards_subdivide_progressively_and_tiny_slivers_drop_free() {
        let small_shard = Hull::cuboid(Vec3::new(0.09, 0.06, 0.003));
        let PlateBreak { chunks, .. } = shatter_plate(&small_shard, Vec3::ZERO, 18, 0.01, 2.0, 5);
        assert!((2..=14).contains(&chunks.len()), "expected progressive subdivision, got {} pieces", chunks.len());

        let tiny_shard = Hull::cuboid(Vec3::new(0.035, 0.025, 0.003));
        let PlateBreak { chunks: tiny_chunks, .. } = shatter_plate(&tiny_shard, Vec3::ZERO, 18, 0.005, 2.0, 7);
        assert!((2..=12).contains(&tiny_chunks.len()), "expected 2..=12 tiny pieces, got {}", tiny_chunks.len());

        let mut world = World::new();
        let frame = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.02, 0.05, 0.05))).with_position(Vec3::new(-0.07, 1.0, 0.0)));
        let pane = world.add_body(Body::new_static(Shape::cuboid(Vec3::new(0.05, 0.05, 0.003))).with_position(Vec3::Y).with_density(2500.0));
        let (frags, _) = world.shatter(pane, Vec3::new(0.0, 1.0, 0.003), 6, 0.01, 1.0, 12);
        for f in &frags {
            let b = world.body(f.body).unwrap();
            if b.mass() < 0.025 {
                let held_to_frame = world.body_joints(f.body).iter().any(|&jh| world.joint(jh).is_some_and(|j| j.a == frame || j.b == frame));
                assert!(!held_to_frame, "tiny sliver ({} kg) should not be welded to frame", b.mass());
            }
        }
    }
}
