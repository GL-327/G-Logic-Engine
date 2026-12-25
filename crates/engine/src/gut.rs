//! Bowel coming out of an opened belly. The small intestine is packed in under the muscle of the belly wall, so a cut
//! through that and wide enough lets loops of it out. Each is a row of points held at even distances, like cloth in
//! `drape`: it's fed out of the wound, then it only hangs and lies there.
//!
//! What pushes it out is the pressure inside the belly (`Human::belly_pressure`): little of it lying slack, most of
//! it stood up, more with every cough. Through a stab's width only the omentum comes, as it does alone in half to
//! three quarters of such wounds, and plugs the hole; bowel follows through that only when they cough or strain
//! (case reports have 12 cm of it through a 2 cm wound). A slash lets loops out at once.

use crate::carve;
use crate::context::{Context, ObjectId};
use crate::flesh::Template;
use crate::meshing::noise;
use glam::{Mat4, Vec3};
use glengine_physics::{BodyHandle, Rng};
use glengine_render::{Material, MeshData, Surface};
use std::f32::consts::TAU;
use std::sync::Arc;

/// Half how thick bowel is, m, how far apart a loop's points end up, and how fast it's pushed out, m/s.
const THICK: f32 = 0.0125;
const APART: f32 = 0.013;
const FED: f32 = 0.2;
/// The narrowest cut anything gets out of, m, and the narrowest bowel gets out of without a cough behind it.
const NARROWEST: f32 = 0.02;
const GAPING: f32 = 0.05;
/// Pressure in the belly of someone stood up, mmHg, which `FED` is at.
const STOOD: f32 = 20.0;

pub(crate) struct Guts {
    object: ObjectId,
    loops: Vec<Loop>,
    /// The most pressure there's been in the belly since it was opened, mmHg: what's out doesn't go back.
    pushed: f32,
    /// How long nothing's moved, s.
    still: f32,
    /// How long nothing's been fed out or pulled at, s, and how long it is since it was last moved on.
    out: f32,
    due: f32,
    /// Where the part of them it comes out of was when it came to rest, and how far into anybody else's foot it was, m.
    lies: Option<(Option<Mat4>, f32)>,
    /// How far that part has carried it since.
    carried: Mat4,
}

struct Loop {
    /// Where its ends go back in, in the standing body; an end that's been cut hangs free.
    ends: [Option<Vec3>; 2],
    /// How far out the mesentery lets it get, the sheet it hangs from that carries its vessels.
    reach: f32,
    segment: usize,
    at: Vec<Vec3>,
    was: Vec<Vec3>,
    /// How far apart its points are so far.
    apart: f32,
    /// The greater omentum, the apron of fat hanging in front of the bowel, which is out first.
    fat: bool,
    /// The pressure in the belly it takes to start it through the wound, mmHg.
    needs: f32,
    looks: Looks,
}

/// How a loop swells and is coloured at each point drawn round it, which stays put however it moves: the noise it's made of was
/// most of what drawing it took. It goes by which of them the loop is, `of`.
#[derive(Default)]
struct Looks {
    of: usize,
    swells: Vec<f32>,
    colors: Vec<Vec3>,
}

/// Points drawn round it.
const SIDES: usize = 14;

impl Looks {
    /// Sees to it there are as many rings as `rings` of them.
    fn upto(&mut self, rings: usize, n: usize, fat: bool) {
        if self.of != n {
            *self = Looks { of: n, ..Looks::default() };
        }
        for i in self.swells.len()..rings {
            // bowel pinches in every few centimetres as it squeezes along (the omentum doesn't)
            let along_cm = (i as f32 * APART * 0.5 + n as f32 * 0.013) * 100.0;
            let pinch = if fat { 0.0 } else { 0.09 * (along_cm * TAU / 4.2).sin().powi(2) };
            self.swells.push(1.0 + 0.16 * noise(Vec3::X * (i as f32 * 0.28 + n as f32 * 40.0), 7) - pinch);
            for turn in sides() {
                let rest = rest_at(i, turn, n);
                // pink, with the vessels that feed it along one side, and smeared with blood
                let vessels = 0.5 * (turn.1 - 0.5).max(0.0) + 0.25 * noise(rest * 130.0, 5).max(0.0);
                // smeared in patches that fade out rather than stop
                let smear = ((noise(rest * 45.0, 11) + 0.15) / 0.45).clamp(0.0, 1.0);
                let bloody = smear * smear * (3.0 - 2.0 * smear) * 0.85;
                self.colors.push(if fat {
                    // yellow fat in lobules, with its vessels running through it
                    let lobes = noise(rest * 160.0, 13).max(0.0);
                    let veins = ((noise(rest * 55.0, 17) - 0.55) * 5.0).clamp(0.0, 1.0);
                    Vec3::new(0.66, 0.5, 0.3).lerp(Vec3::new(0.5, 0.32, 0.17), lobes).lerp(Vec3::new(0.45, 0.06, 0.05), veins).lerp(Vec3::new(0.16, 0.008, 0.006), bloody * 0.8)
                } else {
                    Vec3::new(0.56, 0.27, 0.22).lerp(Vec3::new(0.34, 0.07, 0.06), vessels).lerp(Vec3::new(0.16, 0.008, 0.006), bloody)
                });
            }
        }
    }
}

/// The sine and cosine of the way round to each of the points drawn round a loop.
fn sides() -> [(f32, f32); SIDES] {
    std::array::from_fn(|k| (k as f32 / SIDES as f32 * TAU).sin_cos())
}

/// Where a point round a loop is on it, for the grain of it to stay put.
fn rest_at(i: usize, (sin, cos): (f32, f32), n: usize) -> Vec3 {
    Vec3::new(i as f32 * APART * 0.5, cos * THICK, sin * THICK) + Vec3::Z * n as f32
}

/// Lets bowel out where `cut`, what a wound in the belly took or cut apart, goes wide enough through the muscle in
/// front, and all the way through it, about 3 cm.
pub(crate) fn spill(ctx: &mut Context, h: usize, segment: usize, cut: &[Vec3]) {
    let template = ctx.humans[h].flesh.template.clone();
    let body = &template.quick;
    let front = cut.iter().copied().filter(|p| p.z > 0.03 && (0.96..1.21).contains(&p.y));
    let (wall, inside): (Vec<Vec3>, Vec<Vec3>) = front.partition(|&p| body.depth(p) < 0.03);
    if ctx.humans[h].guts.is_some() || inside.is_empty() {
        return;
    }
    let (low, high) = wall.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &p| (low.min(p), high.max(p)));
    let wide = (high - low).with_z(0.0);
    if wall.is_empty() || wide.max_element() < NARROWEST {
        return;
    }
    let along = if wide.x > wide.y { Vec3::X } else { Vec3::Y };
    let mut rng = Rng::new(ctx.next_seed());
    // the omentum, then a loop of bowel for every 2 cm past the first three; a narrow wound has one waiting behind it
    let count = 2 + ((wide.max_element() - GAPING) / 0.02).clamp(0.0, 3.0) as usize;
    let needs = if wide.max_element() < GAPING { 60.0 } else { 0.0 };
    let mut loops = Vec::new();
    for k in 0..count {
        let t = (k as f32 + rng.range(0.1, 0.9)) / count as f32;
        let middle = low.lerp(high, 0.5) + along * (t - 0.5) * (wide.max_element() - 0.02);
        // out between the lips of the cut there
        let lips: Vec<Vec3> = wall.iter().copied().filter(|&p| (p - middle).dot(along).abs() < 0.02 && body.depth(p) < 0.012).collect();
        if lips.is_empty() {
            continue;
        }
        let root = lips.iter().sum::<Vec3>() / lips.len() as f32;
        let out = carve::way_out(body, root);
        let root = root + out * (body.depth(root) - 0.004);
        let half = rng.range(0.006, 0.018);
        let ends = [root - along * half, root + along * half];
        let (Some(a), Some(b)) = (carve::place(ctx, h, ends[0], segment), carve::place(ctx, h, ends[1], segment)) else { continue };
        let Some(outside) = carve::place(ctx, h, root + out * 0.02, segment) else { continue };
        let fat = loops.is_empty();
        let points = (if fat { rng.range(0.06, 0.16) } else { rng.range(0.14, 0.5) } / APART) as usize;
        // a small arch to begin with, or there'd be no telling which way it goes
        let arch = |i: usize| {
            let t = i as f32 / (points - 1) as f32;
            a.lerp(b, t) + (outside - (a + b) * 0.5) * (t * TAU * 0.5).sin()
        };
        let at: Vec<Vec3> = (0..points).map(arch).collect();
        loops.push(Loop { ends: ends.map(Some), reach: rng.range(0.04, 0.12), segment, was: at.clone(), at, apart: 0.04 / points as f32, fat, needs: if fat { 0.0 } else { needs }, looks: Looks::default() });
    }
    if !loops.is_empty() {
        let object = ctx.spawn_mesh(&MeshData::default(), Mat4::IDENTITY);
        ctx.humans[h].guts = Some(Guts { object, loops, pushed: 0.0, still: 0.0, out: 0.0, due: 0.0, lies: None, carried: Mat4::IDENTITY });
    }
}

/// Cuts through any that's out where a blade's edge went, from `edge` to `to`. Bowel is soft and slippery, so a sharp
/// edge goes through it without being felt.
pub(crate) fn cut(ctx: &mut Context, edge: [Vec3; 2], to: [Vec3; 2]) {
    let swept = [[edge[0], edge[1], to[1]], [edge[0], to[1], to[0]]];
    let through = |a: Vec3, b: Vec3| swept.iter().find_map(|&t| crossing(a, b, t));
    let dir = (to[0] + to[1] - edge[0] - edge[1]).normalize_or(Vec3::Y);
    for h in 0..ctx.humans.len() {
        let Some(guts) = &mut ctx.humans[h].guts else { continue };
        for at in guts.part(through) {
            ctx.gore.wound(at, -dir, dir);
        }
    }
}

/// A bullet `caliber` across parts what it meets square on, and goes on.
pub(crate) fn shoot(ctx: &mut Context, from: Vec3, to: Vec3, caliber: f32) {
    let dir = (to - from).normalize_or(Vec3::Y);
    let wide = THICK * 0.5 + caliber * 0.5;
    let through = |a: Vec3, b: Vec3| {
        let side = dir.cross(b - a).normalize_or(Vec3::Y);
        let between = (a - from).dot(side).abs() < wide;
        let t = (from - a).dot(dir.cross(side)) / (b - a).dot(dir.cross(side));
        let at = a + (b - a) * t;
        (between && (0.0..1.0).contains(&t) && (0.0..from.distance(to)).contains(&(at - from).dot(dir))).then_some(at)
    };
    for h in 0..ctx.humans.len() {
        let Some(guts) = &mut ctx.humans[h].guts else { continue };
        for at in guts.part(through) {
            ctx.gore.wound(at, -dir, dir);
        }
    }
}

/// Where the line from `a` to `b` goes through a triangle.
fn crossing(a: Vec3, b: Vec3, [p, q, r]: [Vec3; 3]) -> Option<Vec3> {
    let normal = (q - p).cross(r - p);
    let (over, under) = ((a - p).dot(normal), (b - p).dot(normal));
    if over * under >= 0.0 {
        return None;
    }
    let at = a.lerp(b, over / (over - under));
    [(p, q), (q, r), (r, p)].iter().all(|&(from, to)| (to - from).cross(at - from).dot(normal) >= 0.0).then_some(at)
}

/// Moves everyone's on by `dt` and draws it where it is, sixty times a second and no more, however many pictures are drawn in one: five
/// people cut open took 2 to 4 ms of every frame.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    const EVERY: f32 = 0.95 / 60.0;
    for h in 0..ctx.humans.len() {
        let Some(mut guts) = ctx.humans[h].guts.take() else { continue };
        guts.due += dt;
        if guts.due > EVERY {
            let dt = std::mem::take(&mut guts.due).min(1.0 / 30.0);
            let moved = guts.step(ctx, h, dt);
            if let Some(object) = ctx.objects.get_mut(guts.object) {
                object.transform = guts.carried;
            }
            if moved {
                if let Some(mesh) = ctx.objects.get(guts.object).map(|o| o.mesh) {
                    ctx.renderer.update_mesh(mesh, &guts.mesh());
                }
            }
        }
        ctx.humans[h].guts = Some(guts);
    }
}

/// One of the person's pieces, to keep bowel out of: what's in it, and the way from the world to the standing body.
struct Solid {
    /// The template of whoever it's a piece of.
    template: Arc<Template>,
    segment: usize,
    inward: Mat4,
    outward: Mat4,
}

/// The fewest points a length of it has; less than that is lost.
const SHORTEST: usize = 6;

impl Guts {
    /// Parts every loop wherever `through` says something went through it between two of its points, and says where.
    fn part(&mut self, through: impl Fn(Vec3, Vec3) -> Option<Vec3>) -> Vec<Vec3> {
        let (mut parted, by) = (Vec::new(), self.carried);
        let mut whole = std::mem::take(&mut self.loops);
        while let Some(mut l) = whole.pop() {
            let Some((i, at)) = (0..l.at.len() - 1).find_map(|i| Some((i, through(by.transform_point3(l.at[i]), by.transform_point3(l.at[i + 1]))?))) else {
                self.loops.push(l);
                continue;
            };
            parted.push(at);
            let rest = Loop { ends: [None, l.ends[1].take()], at: l.at.split_off(i + 1), was: l.was.split_off(i + 1), looks: Looks::default(), ..l };
            whole.extend([l, rest].into_iter().filter(|l| l.at.len() >= SHORTEST));
        }
        if !parted.is_empty() {
            self.stir();
        }
        parted
    }

    /// Has it move by itself again, from where it's been carried.
    fn stir(&mut self) {
        let by = std::mem::replace(&mut self.carried, Mat4::IDENTITY);
        for l in &mut self.loops {
            l.at.iter_mut().for_each(|at| *at = by.transform_point3(*at));
            l.was.clone_from(&l.at);
        }
        (self.lies, self.still, self.out) = (None, 0.0, 0.0);
    }

    /// Whether any of it moved.
    fn step(&mut self, ctx: &Context, h: usize, dt: f32) -> bool {
        if dt <= 0.0 {
            return false;
        }
        let pressure = ctx.humans[h].belly_pressure(ctx);
        self.pushed = self.pushed.max(pressure);
        let flesh = &ctx.humans[h].flesh;
        let roots: Vec<[Option<Vec3>; 2]> = self.loops.iter().map(|l| l.ends.map(|end| carve::place(ctx, h, end?, l.segment))).collect();
        let pulled = self.loops.iter().zip(&roots).any(|(l, r)| r[0].is_some_and(|r| r.distance(l.at[0]) > 0.0005) || r[1].is_some_and(|r| r.distance(l.at[l.at.len() - 1]) > 0.0005));
        // or somebody's foot is in it
        let near = |p: Vec3| self.loops.iter().any(|l| l.at.iter().any(|at| at.distance_squared(p) < 0.04));
        let mut solids = Vec::new();
        for (_, human) in ctx.humans.iter().enumerate().filter(|&(other, _)| other != h) {
            for piece in human.flesh.pieces.iter().filter(|p| matches!(p.segment, 6 | 12)) {
                let Some(body) = ctx.objects.get(piece.object).and_then(|o| ctx.world.body(o.body?)) else { continue };
                if near(body.position) {
                    let outward = body.transform() * Mat4::from_translation(-piece.origin) * Mat4::from_scale(Vec3::splat(human.flesh.scale));
                    solids.push(Solid { template: human.flesh.template.clone(), segment: piece.segment, inward: outward.inverse(), outward });
                }
            }
        }
        let (others, mut own) = (solids.len(), Vec::<BodyHandle>::new());
        for piece in &flesh.pieces {
            let Some(handle) = ctx.objects.get(piece.object).and_then(|o| o.body) else { continue };
            let Some(body) = ctx.world.body(handle) else { continue };
            own.push(handle);
            let outward = body.transform() * Mat4::from_translation(-piece.origin) * Mat4::from_scale(Vec3::splat(flesh.scale));
            solids.push(Solid { template: flesh.template.clone(), segment: piece.segment, inward: outward.inverse(), outward });
        }
        if self.still > 1.0 {
            // Somebody hurt is never quite still, and it's carried along with them as it lies till that shows, or somebody else
            // treads in it. It lay a little way into one thing or another, and that's no reason to stir.
            let on = solids[others..].iter().find(|s| Some(s.segment) == self.loops.first().map(|l| l.segment)).map(|s| s.outward);
            let sunk = self.loops.iter().flat_map(|l| l.at.iter().map(|&at| (at, l.clearance())));
            let sunk = sunk.flat_map(|(at, clearance)| solids[..others].iter().filter_map(move |s| s.depth(s.inward.transform_point3(at), clearance))).map(|found| found.0).fold(0.0, f32::max);
            let &mut (was_on, was_sunk) = self.lies.get_or_insert((on, sunk));
            let by = on.zip(was_on).map_or(Mat4::IDENTITY, |(on, was)| on * was.inverse());
            let far = self.loops.iter().zip(&roots).flat_map(|(l, root)| [(l.at[0], root[0]), (l.at[l.at.len() - 1], root[1])]).filter(|end| end.1.is_some());
            let far = far.map(|(at, _)| by.transform_point3(at).distance(at)).fold(0.0, f32::max);
            if far < 0.02 && sunk < was_sunk + 0.003 {
                self.carried = by;
                return false;
            }
            self.carried = by;
            self.stir();
        }
        let keeps = (-6.0 * dt).exp();
        // Packed in a heap against a belly there may be no place for all of it, and each point was put out of one thing into the next
        // for good, 2 cm a step. Once nothing's pulled at it for a second it goes less and less of the way, and lies as it is.
        let goes = 1.0 / (1.0 + (3.0 * (self.out - 1.0).max(0.0)).powi(2));
        let before: Vec<Vec3> = self.loops.iter().flat_map(|l| l.at.iter().copied()).collect();
        // more coming out than a hair's breadth a second. What's left to come once nothing pushes it any more never does, and waiting for
        // it kept what was out of everybody cut open moving for good, a millisecond of every frame for each of them
        let mut feeding = false;
        for (l, root) in self.loops.iter_mut().zip(&roots) {
            // faster the harder it's pushed, and no further than the most it's been pushed lets it: about half of it
            // lying slack, all of it stood up
            if pressure >= l.needs {
                l.needs = 0.0;
                let far = APART * (0.35 + 0.65 * self.pushed / STOOD).min(1.0);
                let apart = (l.apart + FED * (pressure / STOOD).sqrt() * dt / l.at.len() as f32).min(far.max(l.apart));
                feeding |= (apart - l.apart) * l.at.len() as f32 > 0.001 * dt;
                l.apart = apart;
            }
            for (at, was) in l.at.iter_mut().zip(&mut l.was) {
                let on = (*at - *was) * keeps + ctx.world.gravity * dt * dt;
                *was = *at;
                *at += on.clamp_length_max(0.1);
            }
            for _ in 0..10 {
                l.hold(*root);
            }
        }
        let uncrowded: Vec<Vec3> = self.loops.iter().flat_map(|l| l.at.iter().copied()).collect();
        self.crowd();
        let mut uncrowded = uncrowded.into_iter();
        let mut before = before.into_iter();
        let mut moved = 0.0f32;
        let down = ctx.world.gravity.normalize_or(Vec3::NEG_Y);
        for (l, root) in self.loops.iter_mut().zip(&roots) {
            let clearance = l.clearance();
            let last = l.at.len() - 1;
            for (i, ((at, was), (uncrowded, before))) in l.at.iter_mut().zip(&mut l.was).zip(uncrowded.by_ref().zip(before.by_ref())).enumerate() {
                if (i == 0 && root[0].is_some()) || (i == last && root[1].is_some()) {
                    *at = root[usize::from(i == last)].unwrap();
                    *was = *at;
                    continue;
                }
                *was += *at - uncrowded;
                keep_out(&solids, at, was, clearance);
                let way = *at - before;
                let outside = |b, _: &_| !own.contains(&b);
                let hit = way.try_normalize().and_then(|dir| ctx.world.raycast_filtered(before, dir, way.length() + clearance, outside));
                let floor = || {
                    let above = *at - down * 0.08;
                    ctx.world.raycast_filtered(above, down, 0.08 + clearance, |b, body| !body.is_dynamic() && outside(b, body))
                        .filter(|hit| hit.normal.dot(down) < -0.3 && (before - hit.point).dot(hit.normal) >= -clearance)
                };
                if let Some(hit) = hit.or_else(floor) {
                    put_back(at, was, hit.point + hit.normal * clearance, hit.normal, 0.5);
                }
                let going = (*at - *was) * goes;
                *at = before.lerp(*at, goes);
                *was = *at - going;
                moved = moved.max(at.distance(before));
            }
        }
        // it trembles on what it lies on, and is let off more of that the longer nothing's pulled at it
        self.out = if feeding || pulled { 0.0 } else { self.out + dt };
        self.still = if feeding || moved > (0.02 + 0.03 * self.out) * dt { 0.0 } else { self.still + dt };
        true
    }

    /// Loops lie beside and on top of each other, not through.
    fn crowd(&mut self) {
        let part = |a: &mut Vec3, b: &mut Vec3| {
            let way = *b - *a;
            let far = way.length();
            if far < 2.0 * THICK && far > 1e-5 {
                let push = way * ((THICK - 0.5 * far) / far);
                *a -= push;
                *b += push;
            }
        };
        for i in 0..self.loops.len() {
            let (before, rest) = self.loops.split_at_mut(i);
            let own = &mut rest[0].at;
            for a in before.iter_mut().flat_map(|l| &mut l.at[2..]) {
                own[2..].iter_mut().for_each(|b| part(a, b));
            }
            for k in 4..own.len() {
                let (one, other) = own.split_at_mut(k);
                one[..k - 3].iter_mut().for_each(|a| part(a, &mut other[0]));
            }
        }
    }

    fn mesh(&mut self) -> MeshData {
        let mut mesh = MeshData::default();
        let sides = sides();
        for (n, l) in self.loops.iter_mut().enumerate() {
            let base = mesh.vertices.len() as u32;
            let of = |i: usize| l.at[i.min(l.at.len() - 1)];
            // rounded off with a point between each two, on the cubic through four
            let path: Vec<Vec3> = (0..2 * l.at.len() - 1)
                .map(|i| if i % 2 == 0 { of(i / 2) } else { ((of(i / 2) + of(i / 2 + 1)) * 9.0 - of((i / 2).saturating_sub(1)) - of(i / 2 + 2)) / 16.0 })
                .collect();
            let last = path.len() - 1;
            l.looks.upto(path.len(), n, l.fat);
            // the omentum's a flat apron, not a tube
            let (wide, flat) = if l.fat { (1.8, 0.35) } else { (1.0, 1.0) };
            let mut across = Vec3::X;
            for (i, &middle) in path.iter().enumerate() {
                let along = (path[(i + 1).min(last)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y);
                across = across.reject_from(along).normalize_or(along.any_orthonormal_vector());
                let over = along.cross(across);
                // squeezed where it comes out
                let in_by = |end: usize, k: usize| l.ends[end].map_or(usize::MAX, |_| k);
                let free = (0.45 + 0.18 * in_by(0, i).min(in_by(1, last - i)).min(9) as f32).min(1.0);
                let round = free * THICK * l.looks.swells[i];
                for (k, (sin, cos)) in sides.into_iter().enumerate() {
                    let shape = across * cos * wide + over * sin * flat;
                    let normal = (across * cos * flat + over * sin * wide).normalize();
                    mesh.add_moved_vertex(middle + shape * round, rest_at(i, (sin, cos), n), normal, Material::new(l.looks.colors[i * SIDES + k], 0.24, 0.0, Surface::Plain));
                }
            }
            // a cut end is turned in a little on what was in it
            for (end, i, next) in [(0, 0, 1), (1, last, last - 1)] {
                if l.ends[end].is_none() {
                    let (middle, out) = (path[i], (path[i] - path[next]).normalize_or(Vec3::Y));
                    let center = mesh.vertices.len() as u32;
                    mesh.add_moved_vertex(middle - out * 0.004, Vec3::new(i as f32 * APART * 0.5, 0.0, n as f32), out, Material::new(Vec3::new(0.2, 0.03, 0.02), 0.2, 0.0, Surface::Plain));
                    for k in 0..SIDES as u32 {
                        let (a, b) = (base + (i * SIDES) as u32 + k, base + (i * SIDES) as u32 + (k + 1) % SIDES as u32);
                        mesh.indices.extend(if end == 0 { [center, b, a] } else { [center, a, b] });
                    }
                }
            }
            for i in 0..last as u32 {
                for k in 0..SIDES as u32 {
                    let next = (k + 1) % SIDES as u32;
                    let [a, b, c, d] = [i * SIDES as u32 + k, i * SIDES as u32 + next, (i + 1) * SIDES as u32 + k, (i + 1) * SIDES as u32 + next].map(|v| base + v);
                    mesh.indices.extend([a, b, c, b, d, c]);
                }
            }
        }
        mesh
    }
}

impl Loop {
    fn clearance(&self) -> f32 {
        if self.fat { 1.8 * THICK } else { THICK }
    }

    /// Keeps its ends where they go in, its points as far apart as they should be, and it from folding tighter than
    /// bowel does.
    fn hold(&mut self, root: [Option<Vec3>; 2]) {
        let last = self.at.len() - 1;
        for (gap, long) in [(3, 2.2 * self.apart), (1, self.apart)] {
            for i in 0..=last - gap {
                let way = self.at[i + gap] - self.at[i];
                let far = way.length().max(1e-5);
                if gap == 3 && far > long {
                    continue;
                }
                let pull = way * (0.5 * (far - long) / far);
                self.at[i] += pull;
                self.at[i + gap] -= pull;
            }
        }
        // a length that's cut free at one end has lost the sheet that held it there
        if let Some(middle) = root[0].zip(root[1]).map(|(a, b)| (a + b) * 0.5) {
            for at in &mut self.at {
                *at = middle + (*at - middle).clamp_length_max(self.reach);
            }
        }
        self.at[0] = root[0].unwrap_or(self.at[0]);
        self.at[last] = root[1].unwrap_or(self.at[last]);
    }
}

/// Puts a point that's got into something back at `to`, on top of it, `out` being the way out of it there. Bowel lands without
/// bouncing and keeps `slips` of how fast it slides: how far in it had got used to be thrown in as speed, and it hopped on whoever it
/// lay on, a meter a second, for good.
fn put_back(at: &mut Vec3, was: &mut Vec3, to: Vec3, out: Vec3, slips: f32) {
    let going = *at - *was;
    *at = to;
    *was = to - (going - out * going.dot(out).min(0.0)) * slips;
}

/// Puts a point of a loop that's got into them back on top of their skin.
fn keep_out(solids: &[Solid], at: &mut Vec3, was: &mut Vec3, clearance: f32) {
    for solid in solids {
        let p = solid.inward.transform_point3(*at);
        if let Some((depth, out)) = solid.depth(p, clearance) {
            put_back(at, was, solid.outward.transform_point3(p + out * depth), solid.outward.transform_vector3(out).normalize(), 0.6);
        }
    }
}

impl Solid {
    /// How much nearer than `clearance` to their skin `p` is, or how deep under it, and the way out, if it's near this part of them.
    fn depth(&self, p: Vec3, clearance: f32) -> Option<(f32, Vec3)> {
        let t = &self.template;
        let clearance = self.inward.x_axis.truncate().length() * clearance;
        let (depth, out) = t.depths.at(p)?;
        if depth + clearance <= 0.0 {
            return None;
        }
        // By what's under the skin there, since a belly stands out further than what's collided with: going by that alone, bowel
        // sank a centimetre into it before it was found to be in at all, was put back on top, and sank again, for good.
        let under = t.cells.at(p - out * (0.008 - depth).max(0.0)).is_some_and(|(segment, _)| segment == self.segment);
        (under || t.depth_in(self.segment, p) >= -clearance - 0.008).then_some((depth + clearance, out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::human::spawn_human;
    use glengine_physics::{Body, Shape};

    #[test]
    fn a_blade_through_bowel_leaves_two_lengths_of_it() {
        let at: Vec<Vec3> = (0..30).map(|i| Vec3::new(i as f32 * APART, 0.0, 0.0)).collect();
        let whole = || Guts { object: ObjectId::from_bits(0), loops: vec![Loop { ends: [Some(Vec3::ZERO), Some(Vec3::X)], reach: 0.1, segment: 1, was: at.clone(), at: at.clone(), apart: APART, needs: 0.0, fat: false, looks: Looks::default() }], pushed: 0.0, still: 5.0, out: 0.0, due: 0.0, lies: None, carried: Mat4::IDENTITY };
        let mut guts = whole();
        let blade = |x: f32| move |a: Vec3, b: Vec3| crossing(a, b, [Vec3::new(x, -0.1, -0.1), Vec3::new(x, 0.1, -0.1), Vec3::new(x, 0.0, 0.2)]);
        assert_eq!(guts.part(blade(0.2)).len(), 1);
        let mut lengths: Vec<(usize, [bool; 2])> = guts.loops.iter().map(|l| (l.at.len(), l.ends.map(|e| e.is_some()))).collect();
        lengths.sort();
        assert_eq!(lengths, [(14, [false, true]), (16, [true, false])]);
        assert!(guts.still == 0.0 && guts.part(blade(0.9)).is_empty());
    }

    #[cfg(windows)]
    /// Someone stood on a floor with bowel out of a level cut `wide` across the belly, after `seconds`.
    fn opened(wide: f32, seconds: f32) -> Option<Vec<Vec3>> {
        let mut found = None;
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(10.0, 0.5, 10.0))).with_position(Vec3::NEG_Y * 0.5), Material::CONCRETE);
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let half = wide * 0.5;
            let cut: Vec<Vec3> = (0..60).flat_map(|i| (0..40).map(move |k| Vec3::new(-half + wide * i as f32 / 59.0, 1.1, 0.05 + 0.002 * k as f32))).collect();
            spill(ctx, h, 1, &cut);
            if let Some(guts) = &ctx.humans[h].guts {
                assert!(guts.loops[0].fat && !guts.loops[1..].iter().any(|l| l.fat), "the omentum comes out first, and only once");
            }
            for _ in 0..(seconds * 60.0) as usize {
                ctx.step_physics(1.0 / 60.0);
                step(ctx, 1.0 / 60.0);
            }
            found = ctx.humans[h].guts.as_ref().map(|g| g.loops.iter().flat_map(|l| l.at.clone()).collect());
        });
        found
    }

    #[cfg(windows)]
    #[test]
    fn bowel_comes_out_of_a_wide_cut_and_hangs() {
        assert!(opened(0.015, 0.1).is_none(), "nothing gets out of a cut 15 mm wide");
        let plugged = opened(0.03, 3.0).expect("a cut 3 cm wide lets the omentum out");
        let reach = |points: &[Vec3]| points.iter().map(|p| p.z).fold(f32::MIN, f32::max) - points.iter().map(|p| p.z).fold(f32::MAX, f32::min);
        assert!(reach(&plugged) < 0.2, "bowel came out of a 3 cm cut with nothing pushing it");
        let points = opened(0.14, 4.0).expect("a cut 14 cm wide lets it out");
        assert!(points.iter().all(|p| p.is_finite() && p.y > 0.0 && p.length() < 2.5), "it's flown off");
        let (low, high) = points.iter().fold((f32::MAX, f32::MIN), |(low, high), p| (low.min(p.y), high.max(p.y)));
        assert!(high - low > 0.06, "it only hangs {:.3} m", high - low);
    }

    #[cfg(windows)]
    #[test]
    fn whats_come_out_comes_to_rest_and_goes_with_them() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.repeat(3, 1);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(10.0, 0.5, 10.0))).with_position(Vec3::NEG_Y * 0.5), Material::CONCRETE);
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            (0..2).for_each(|_| ctx.step_physics(1.0 / 60.0));
            for i in 0..5 {
                let edge = |i: usize| [Vec3::new(-0.5, 1.12, 0.36 - 0.12 * i as f32), Vec3::new(0.5, 1.07, 0.36 - 0.12 * i as f32)];
                ctx.chop(edge(i), edge(i + 1), 90.0, 400.0);
                ctx.step_physics(1.0 / 60.0);
            }
            for _ in 0..600 {
                ctx.step_physics(1.0 / 60.0);
                step(ctx, 1.0 / 60.0);
            }
            let guts = ctx.humans[h].guts.as_ref().expect("a belly cut right across lets it out");
            assert!(guts.lies.is_some(), "it's still moving by itself after ten seconds");
            let was = guts.carried;
            // dragged off by a leg, they take it with them
            for part in ctx.humans[h].parts.clone() {
                let Some(body) = ctx.objects.get(part).and_then(|o| o.body) else { continue };
                ctx.world.body_mut(body).unwrap().position.x += 0.01;
            }
            step(ctx, 1.0 / 60.0);
            let guts = ctx.humans[h].guts.as_ref().unwrap();
            let went = guts.carried.transform_point3(guts.loops[0].at[0]) - was.transform_point3(guts.loops[0].at[0]);
            assert!(guts.lies.is_some() && (went - Vec3::X * 0.01).length() < 0.002, "it went {went}");
        });
    }
}
