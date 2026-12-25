//! A closed test circuit. Collision follows the road sections, with one batched mesh per stretch.

use std::f32::consts::PI;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use glengine::glam::{Mat4, Vec2, Vec3, Vec4};
use glengine::physics::{Body, Hull, Shape};
use glengine::render::{Material, MeshData, Surface};
use glengine::{spawn_car, spawn_roadster, Context, Ignition, KeyCode, FIXED_DT};

const HALF_ROAD: f32 = 6.0;
const ASPHALT: Material = Material::new(Vec3::new(0.105, 0.109, 0.118), 0.94, 0.0, Surface::Stone);
const GRASS: Material = Material::new(Vec3::new(0.17, 0.24, 0.087), 0.96, 0.0, Surface::Plain);
const GRAVEL: Material = Material::new(Vec3::new(0.41, 0.32, 0.21), 0.98, 0.0, Surface::Stone);
const WHITE: Material = Material::new(Vec3::new(0.82, 0.82, 0.76), 0.78, 0.0, Surface::Plain);
const RED: Material = Material::new(Vec3::new(0.55, 0.046, 0.039), 0.8, 0.0, Surface::Plain);
const RUBBER: Material = Material::new(Vec3::new(0.043, 0.044, 0.04), 0.9, 0.0, Surface::Plain);

#[derive(Clone, Copy)]
struct Section {
    pos: Vec3,
    direction: Vec2,
    distance: f32,
    bank: f32,
    curvature: f32,
}

impl Section {
    fn at(self, across: f32) -> Vec3 {
        self.pos + Vec3::new(self.direction.y, self.bank, -self.direction.x) * across
    }

    fn yaw(self) -> f32 {
        self.direction.x.atan2(self.direction.y)
    }
}

struct Course {
    points: Vec<Section>,
    length: f32,
}

impl Course {
    fn new() -> Self {
        // x, z and the amount cut off each adjoining straight to fit the circular corner.
        let corners = [
            (0.0, -240.0, 36.0), (0.0, 510.0, 88.0), (130.0, 585.0, 59.0),
            (270.0, 497.0, 64.0), (270.0, 150.0, 64.0), (158.0, 52.0, 44.0),
            (273.0, 16.0, 33.0), (343.0, -32.0, 42.0), (344.0, -179.0, 53.0),
            (235.0, -274.0, 70.0), (96.0, -220.0, 38.0),
        ].map(|(x, z, trim)| (Vec2::new(x, z), trim));
        let way = |i: usize| corners[i % corners.len()].0;
        let mut samples = Vec::new();
        let mut last = Vec2::ZERO;
        for (i, &(point, trim)) in corners.iter().enumerate() {
            let inwards = (point - way(i + corners.len() - 1)).normalize();
            let outwards = (way(i + 1) - point).normalize();
            let turn = inwards.angle_to(outwards);
            let entry = point - trim * inwards;
            let exit = point + trim * outwards;
            if i != 0 {
                assert!((entry - last).dot(inwards) > 0.0);
                let n = (entry.distance(last) / 13.0).ceil() as usize;
                for j in 1..n {
                    samples.push((last.lerp(entry, j as f32 / n as f32), inwards, 0.0));
                }
            }
            let radius = trim / (0.5 * turn.abs()).tan();
            let center = entry + inwards.perp() * radius * turn.signum();
            let n = (turn.abs() * radius / 5.0).ceil().max(4.0) as usize;
            for j in 0..=n {
                let f = j as f32 / n as f32;
                let rotation = Vec2::from_angle(turn * f);
                let pos = center + rotation.rotate(entry - center);
                let curvature = turn.signum() / radius;
                samples.push((pos, rotation.rotate(inwards), curvature));
            }
            last = exit;
        }
        let first = samples[0].0;
        let n = (first.distance(last) / 13.0).ceil() as usize;
        for j in 1..n {
            samples.push((last.lerp(first, j as f32 / n as f32), (first - last).normalize(), 0.0));
        }

        let start = samples.iter().enumerate().min_by(|(_, a), (_, b)| {
            a.0.distance_squared(Vec2::new(0.0, -160.0)).total_cmp(&b.0.distance_squared(Vec2::new(0.0, -160.0)))
        }).unwrap().0;
        samples.rotate_left(start);
        let mut distance = 0.0;
        let mut prev = samples[0].0;
        let len = samples.len();
        let points: Vec<_> = samples.iter().enumerate().map(|(i, &(p, direction, curvature))| {
            distance += p.distance(prev);
            prev = p;
            // A smooth crest on the straight and a smaller rise on the far side.
            let rise = |x: f32, z: f32, width: f32| (-p.distance_squared(Vec2::new(x, z)) / width.powi(2)).exp();
            let height = 0.25 + 6.5 * rise(0.0, 210.0, 72.0) + 3.8 * rise(274.0, 320.0, 75.0);
            let k = (samples[(i + len - 2) % len].2 + 2.0 * curvature + samples[(i + 2) % len].2) * 0.25;
            Section { pos: Vec3::new(p.x, height, p.y), direction, distance, bank: (k * 3.0).clamp(-0.077, 0.077), curvature }
        }).collect();
        let length = distance + prev.distance(samples[0].0);
        Self { points, length }
    }

    fn at(&self, distance: f32) -> Section {
        let s = distance.rem_euclid(self.length);
        let i = self.points.partition_point(|p| p.distance <= s) - 1;
        let a = self.points[i];
        let b = self.points[(i + 1) % self.points.len()];
        let end = if b.distance == 0.0 { self.length } else { b.distance };
        let f = (s - a.distance) / (end - a.distance);
        Section {
            pos: a.pos.lerp(b.pos, f),
            direction: a.direction.lerp(b.direction, f).normalize(),
            distance: s,
            bank: a.bank + (b.bank - a.bank) * f,
            curvature: a.curvature + (b.curvature - a.curvature) * f,
        }
    }

    fn project(&self, p: Vec3, near: usize, radius: usize) -> (usize, f32, f32) {
        let p = Vec2::new(p.x, p.z);
        let len = self.points.len();
        let mut nearest = (near, 0.0, f32::INFINITY);
        for j in 0..=(2 * radius).min(len - 1) {
            let i = (near + len + j - radius) % len;
            let a = self.points[i];
            let b = self.points[(i + 1) % len];
            let edge = Vec2::new(b.pos.x - a.pos.x, b.pos.z - a.pos.z);
            let offset = p - Vec2::new(a.pos.x, a.pos.z);
            let f = (offset.dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
            let error = (offset - f * edge).length_squared();
            if error < nearest.2 {
                let end = if i + 1 == len { self.length } else { b.distance };
                nearest = (i, a.distance + f * (end - a.distance), error);
            }
        }
        (nearest.0, nearest.1.rem_euclid(self.length), nearest.2.sqrt())
    }

    fn build(&self, ctx: &mut Context) {
        ctx.spawn_road_surface(Body::new_static(Shape::Plane).with_friction(0.55), 0.60, 0.78);
        let mut field = MeshData::default();
        field.add_polygon(&[
            Vec3::new(-850.0, 0.0, -900.0), Vec3::new(-850.0, 0.0, 900.0),
            Vec3::new(1000.0, 0.0, 900.0), Vec3::new(1000.0, 0.0, -900.0),
        ], Vec3::Y, GRASS);
        ctx.spawn_mesh(&field, Mat4::IDENTITY);

        let mut batch = MeshData::default();
        for i in 0..self.points.len() {
            let a = self.points[i];
            let b = self.points[(i + 1) % self.points.len()];
            strip(ctx, &mut batch, [a.at(-HALF_ROAD), a.at(HALF_ROAD), b.at(-HALF_ROAD), b.at(HALF_ROAD)], ASPHALT, (1.0, 0.0));
            for side in [-1.0, 1.0] {
                let edge = side * HALF_ROAD;
                let inner = side * (HALF_ROAD - 0.20);
                quad(&mut batch, [a.at(inner), a.at(edge), b.at(inner), b.at(edge)].map(|p| p + Vec3::Y * 0.014), WHITE);
                let kerb = a.curvature.abs() > 0.003 && a.curvature.signum() == -side;
                let runoff = a.curvature.abs() > 0.006 && a.curvature.signum() == side;
                let shoulder = side * (HALF_ROAD + 0.95);
                let surround = side * if runoff { 19.0 } else { 12.0 };
                let outer = side * if kerb { 25.0_f32.min(0.82 / a.curvature.abs()) } else { 25.0 };
                let outer_level = |p: Vec3| p.with_y(0.015);
                let run_level = |s: Section| s.at(surround).with_y(0.45 * s.pos.y + 0.03);
                let kerb_bump = Vec3::Y * if kerb { 0.046 } else { 0.0 };
                let shoulder_at = |s: Section| s.at(shoulder) + kerb_bump * 0.5;
                let edge_at = |s: Section| s.at(edge) + kerb_bump;
                let kerb_mat = if i % 2 == 0 { RED } else { WHITE };
                let earth = if runoff { (GRAVEL, (0.76, 0.82)) } else { (GRASS, (0.60, 0.78)) };
                let lip = if kerb { (kerb_mat, (0.89, 0.05)) } else { earth };
                strip(ctx, &mut batch, [edge_at(a), shoulder_at(a), edge_at(b), shoulder_at(b)], lip.0, lip.1);
                strip(ctx, &mut batch, [shoulder_at(a), run_level(a), shoulder_at(b), run_level(b)], earth.0, earth.1);
                strip(ctx, &mut batch, [run_level(a), outer_level(a.at(outer)), run_level(b), outer_level(b.at(outer))], GRASS, (0.60, 0.78));
                if runoff || side < 0.0 && a.distance < 80.0 {
                    let at = run_level(a);
                    let to = run_level(b);
                    barrier(ctx, &mut batch, at, to);
                    if runoff && i % 3 == 0 {
                        tires(ctx, &mut batch, at - (a.at(side) - a.pos).with_y(0.0) * 0.76, a.yaw());
                    }
                }
            }
            if i % 12 == 11 || i + 1 == self.points.len() {
                ctx.spawn_mesh(&batch, Mat4::IDENTITY);
                batch = MeshData::default();
            }
        }

        let mut marks = MeshData::default();
        let a = self.at(-0.4);
        let b = self.at(0.4);
        for i in 0..16 {
            let l = -HALF_ROAD + i as f32 * (2.0 * HALF_ROAD / 16.0);
            let r = l + 2.0 * HALF_ROAD / 16.0;
            let m = self.points[0];
            let [a, m, b] = [a, m, b].map(|mut s| { s.pos.y += 0.021; s });
            quad(&mut marks, [a.at(l), a.at(r), m.at(l), m.at(r)], if i % 2 == 0 { WHITE } else { RUBBER });
            quad(&mut marks, [m.at(l), m.at(r), b.at(l), b.at(r)], if i % 2 == 0 { RUBBER } else { WHITE });
        }
        ctx.spawn_mesh(&marks, Mat4::IDENTITY);
        let line = self.points[0];
        for across in [-6.7, 6.7] {
            let position = line.at(across) + Vec3::Y * 2.65;
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.12, 2.65, 0.12))).with_position(position), Material::STEEL);
        }
        ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(6.85, 0.22, 0.20))).with_position(line.pos + Vec3::Y * 5.25), Material::STEEL);
    }
}

fn quad(mesh: &mut MeshData, [a, b, c, d]: [Vec3; 4], material: Material) {
    for mut triangle in [[a, c, b], [b, c, d]] {
        let mut normal = (triangle[1] - triangle[0]).cross(triangle[2] - triangle[0]).normalize_or(Vec3::Y);
        if normal.y < 0.0 {
            triangle.swap(1, 2);
            normal = -normal;
        }
        mesh.add_polygon(&triangle, normal, material);
    }
}

fn strip(ctx: &mut Context, mesh: &mut MeshData, top: [Vec3; 4], material: Material, (grip, loose): (f32, f32)) {
    quad(mesh, top, material);
    let center = top.iter().sum::<Vec3>() * 0.25;
    let points = top.map(|p| p - center);
    let [a, b, c, d] = points;
    let normal = (b - a).cross(c - a).normalize_or_zero();
    let faces: &[&[Vec3]] = if (d - a).dot(normal).abs() < 0.001 {
        &[&points]
    } else {
        &[&[a, b, c], &[b, c, d]]
    };
    for &face in faces {
        let points: Vec<_> = face.iter().copied().chain(face.iter().map(|&p| p - Vec3::Y * 0.28)).collect();
        if let Some(hull) = Hull::from_points(&points) {
            let body = Body::new_static(Shape::Hull(Arc::new(hull))).with_position(center).with_friction(grip).with_top_contacts_only();
            ctx.spawn_road_surface(body, grip, loose);
        }
    }
}

fn fixed_box(ctx: &mut Context, mesh: &mut MeshData, at: Vec3, half: Vec3, yaw: f32, material: Material) {
    let turn = glengine::glam::Quat::from_rotation_y(yaw);
    let body = Body::new_static(Shape::cuboid(half)).with_rotation(turn).with_position(at).with_friction(0.7);
    ctx.spawn_road_surface(body, 0.82, 0.1);
    let mut box_mesh = MeshData::cuboid(half, material);
    for v in &mut box_mesh.vertices {
        v.position = (turn * Vec3::from(v.position) + at).to_array();
        v.normal = (turn * Vec3::from(v.normal)).to_array();
        v.rest = v.position;
    }
    mesh.append(&box_mesh);
}

fn barrier(ctx: &mut Context, mesh: &mut MeshData, at: Vec3, to: Vec3) {
    let line = to - at;
    let yaw = line.x.atan2(line.z);
    fixed_box(ctx, mesh, (at + to) * 0.5 + Vec3::Y * 0.29, Vec3::new(0.25, 0.52, 0.5 * line.length() + 0.02), yaw, Material::CONCRETE);
}

fn tires(ctx: &mut Context, mesh: &mut MeshData, at: Vec3, yaw: f32) {
    let turn = glengine::glam::Quat::from_rotation_y(yaw);
    for z in [-0.83, 0.0, 0.83] {
        let center = at + turn * Vec3::Z * z;
        for stack in 0..3 {
            let y = stack as f32 * 0.22 - 0.04;
            let p = |i: usize, r: f32, height: f32| {
                let angle = i as f32 * PI / 6.0;
                center + Vec3::new(r * angle.cos(), height, r * angle.sin())
            };
            for i in 0..12 {
                let n = i + 1;
                let lo = y;
                let hi = y + 0.21;
                let out = p(i, 1.0, 0.0).with_y(center.y) - center;
                mesh.add_polygon(&[p(i, 0.41, lo), p(i, 0.41, hi), p(n, 0.41, hi), p(n, 0.41, lo)], out, RUBBER);
                quad(mesh, [p(i, 0.25, hi), p(i, 0.41, hi), p(n, 0.25, hi), p(n, 0.41, hi)], RUBBER);
            }
        }
    }
    let body = Body::new_static(Shape::cuboid(Vec3::new(0.40, 0.34, 1.24))).with_position(at + Vec3::Y * 0.29).with_rotation(turn).with_friction(0.93);
    ctx.spawn_road_surface(body, 0.75, 0.1);
}

#[derive(Default)]
struct LapClock {
    start: Option<f32>,
    previous: Option<(f32, f32)>,
    sectors: usize,
    valid: bool,
    splits: Vec<(f32, f32)>,
    best: Vec<(f32, f32)>,
    last: Option<f32>,
    laps: u32,
}

impl LapClock {
    fn reset(&mut self) {
        self.start = None;
        self.previous = None;
        self.sectors = 0;
        self.splits.clear();
    }

    fn update(&mut self, s: f32, offset: f32, time: f32, length: f32) {
        let Some((old, then)) = self.previous.replace((s, time)) else { return };
        let ds = (s - old + 0.5 * length).rem_euclid(length) - 0.5 * length;
        self.valid &= offset < 18.0 && ds.abs() < 30.0;
        if ds <= 0.0 || ds > 30.0 {
            return;
        }
        if old > s && offset < HALF_ROAD + 1.0 {
            let crossing = then + (time - then) * (length - old) / ds;
            if let Some(start) = self.start.filter(|_| self.valid && self.sectors == 3) {
                let time = crossing - start;
                self.last = Some(time);
                self.laps += 1;
                if self.best.last().is_none_or(|&(_, best)| time < best) {
                    self.splits.push((length, time));
                    std::mem::swap(&mut self.best, &mut self.splits);
                }
            }
            self.start = Some(crossing);
            self.valid = true;
            self.sectors = 0;
            self.splits.clear();
            self.splits.push((0.0, 0.0));
        }
        if let Some(start) = self.start.filter(|_| self.valid) {
            if self.sectors < 3 && old < length * (self.sectors + 1) as f32 / 4.0 && s >= length * (self.sectors + 1) as f32 / 4.0 {
                self.sectors += 1;
            }
            if self.splits.last().is_none_or(|&(last, _)| s - last >= 2.0) {
                self.splits.push((s, time - start));
            }
        }
    }

    fn gap(&self, s: f32, time: f32) -> Option<f32> {
        let i = self.best.partition_point(|&(at, _)| at <= s);
        let &(next, next_time) = self.best.get(i)?;
        let &(prev, prev_time) = self.best.get(i.checked_sub(1)?)?;
        let paired = prev_time + (next_time - prev_time) * (s - prev) / (next - prev);
        self.valid.then_some(time - self.start? - paired)
    }
}

pub struct Track {
    course: Course,
    lap: LapClock,
    near: usize,
    other_near: usize,
    chase: bool,
    benchmark: Option<Benchmark>,
}

impl Track {
    pub fn enter(ctx: &mut Context, benchmark: Option<PathBuf>) -> Self {
        let course = Course::new();
        let mut track = Self { course, lap: LapClock::default(), near: 0, other_near: 0, chase: true,
            benchmark: benchmark.map(Benchmark::new) };
        track.rebuild(ctx);
        track
    }

    pub fn rebuild(&mut self, ctx: &mut Context) {
        ctx.clear();
        ctx.time_scale = 1.0;
        self.course.build(ctx);
        let a = self.course.at(-13.0);
        let (second, lanes, rolling) = if self.benchmark.is_some() {
            (85.0, [0.0, 0.0], 27.8)
        } else {
            (-28.0, [-1.7, 1.7], 0.0)
        };
        let b = self.course.at(second);
        spawn_roadster(ctx, a.at(lanes[0]), a.yaw(), rolling);
        spawn_car(ctx, b.at(lanes[1]), b.yaw(), rolling);
        for car in &mut ctx.cars {
            car.ignition = Ignition::started(1);
        }
        self.near = self.course.project(a.pos, 0, self.course.points.len() / 2).0;
        self.other_near = self.course.project(b.pos, 0, self.course.points.len() / 2).0;
        self.lap.reset();
        ctx.chase_car(0);
        println!("Circuit {:.0} m, {}, {} physics bodies.", self.course.length, ctx.renderer.adapter_name(), ctx.world.body_count());
    }

    pub fn update(&mut self, ctx: &mut Context, panel: bool) {
        if ctx.input.key_pressed(KeyCode::KeyR) && !panel {
            self.rebuild(ctx);
        }
        let Some((at, facing)) = ctx.cars[0].place(ctx, Vec3::ZERO) else { return };
        let (near, s, offset) = self.course.project(at, self.near, 8);
        self.near = near;
        let time = ctx.timings.steps as f32 * FIXED_DT;
        self.lap.update(s, offset, time, self.course.length);

        if self.benchmark.is_some() {
            self.pilot(ctx, 0, s);
            if let Some((at, _)) = ctx.cars[1].place(ctx, Vec3::ZERO) {
                let (near, s, _) = self.course.project(at, self.other_near, 8);
                self.other_near = near;
                self.pilot(ctx, 1, s);
            }
        } else if !panel {
            let held = |a, b| (ctx.input.key_down(a) || ctx.input.key_down(b)) as u8 as f32;
            let throttle = held(KeyCode::KeyW, KeyCode::ArrowUp);
            let brake = held(KeyCode::KeyS, KeyCode::ArrowDown);
            let steer = held(KeyCode::KeyA, KeyCode::ArrowLeft) - held(KeyCode::KeyD, KeyCode::ArrowRight);
            let speed = ctx.cars[0].drive_readout(ctx).map_or(0.0, |d| d.speed);
            let car = &mut ctx.cars[0];
            (car.throttle, car.brake, car.steer) = if throttle == 0.0 && speed < 0.5 && car.drive_controls.gear.is_none() {
                (-0.4 * brake, 0.0, steer)
            } else {
                (throttle, brake, steer)
            };
            crate::motoring::controls(ctx, 0, &mut self.chase, false);
        } else {
            let car = &mut ctx.cars[0];
            (car.throttle, car.brake, car.steer) = (0.0, 0.0, 0.0);
        }
        if self.chase {
            ctx.chase_car(0);
        } else {
            let eye = at + facing * Vec3::new(-0.36, 1.12, -0.01);
            super::look_at(ctx, eye, eye + facing * Vec3::Z);
        }

        crate::motoring::dashboard(ctx, 0);
        self.hud(ctx, s, time);
        if let Some(benchmark) = &mut self.benchmark {
            benchmark.update(ctx, self.lap.last, self.lap.laps);
        }
    }

    fn pilot(&self, ctx: &mut Context, car: usize, s: f32) {
        let Some((at, rotation)) = ctx.cars[car].place(ctx, Vec3::ZERO) else { return };
        let speed = ctx.cars[car].drive_readout(ctx).map_or(0.0, |d| d.speed);
        let preview = (speed * 0.78).max(8.0);
        let target = rotation.conjugate() * (self.course.at(s + preview).pos - at);
        let spec = ctx.cars[car].drive_spec();
        let steer = (2.0 * spec.wheelbase * target.x / target.length_squared().max(4.0)).atan() / spec.steering.center_angle(1.0);
        let mut allowed = if car == 0 { 45.5_f32 } else { 44.5_f32 };
        for i in 0..10 {
            let distance = 8.0 + i as f32 * 13.0;
            let curve = self.course.at(s + distance).curvature.abs();
            let braking = (distance - 0.45 * preview).max(0.0);
            allowed = allowed.min((4.7 / curve.max(0.0001) + 2.0 * 5.5 * braking).sqrt());
        }
        let car = &mut ctx.cars[car];
        car.steer = steer;
        car.throttle = (0.19 + 0.42 * (allowed - speed)).clamp(0.0, 1.0);
        car.brake = (0.34 * (speed - allowed - 0.45)).clamp(0.0, 1.0);
    }

    fn hud(&self, ctx: &mut Context, s: f32, time: f32) {
        let x = ctx.renderer.size().0 as f32 - 290.0;
        let light = Vec4::new(0.94, 0.95, 0.92, 1.0);
        let dim = Vec4::new(0.69, 0.72, 0.71, 1.0);
        ctx.ui.rect(Vec2::new(x - 10.0, 38.0), Vec2::new(280.0, 101.0), Vec4::new(0.04, 0.05, 0.055, 0.85));
        let clock = |t: f32| format!("{}:{:06.3}", (t / 60.0) as u32, t % 60.0);
        let lap = match self.lap.start {
            None => "Cross the line to start".to_owned(),
            Some(t) if self.lap.valid => format!("Lap {}    {}", self.lap.laps + 1, clock(time - t)),
            Some(_) => "Lap invalid".to_owned(),
        };
        let best = self.lap.best.last().map_or("--:--.---".into(), |&(_, t)| clock(t));
        let gap = self.lap.gap(s, time).map_or("--".into(), |t| format!("{t:+.3}"));
        ctx.ui.text(Vec2::new(x, 46.0), 15.0, light, &lap);
        ctx.ui.text(Vec2::new(x, 70.0), 12.0, light, &format!("Best {best}     Gap {gap}"));
        ctx.ui.text(Vec2::new(x, 92.0), 10.0, dim, "WASD drive     R reset");
        ctx.ui.text(Vec2::new(x, 113.0), 10.0, dim, "F3 camera     Tab panel");
    }
}

struct Benchmark {
    dir: PathBuf,
    start: Instant,
    window: Instant,
    frames: u32,
    runs: Vec<f64>,
    top: [f32; 2],
}

impl Benchmark {
    fn new(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).expect("create track benchmark directory");
        let now = Instant::now();
        Self { dir, start: now, window: now, frames: 0, runs: Vec::new(), top: [0.0; 2] }
    }

    fn update(&mut self, ctx: &mut Context, last: Option<f32>, laps: u32) {
        for (i, high) in self.top.iter_mut().enumerate() {
            if let Some(readout) = ctx.cars[i].drive_readout(ctx) {
                *high = high.max(readout.speed * 3.6);
            }
        }
        if self.start.elapsed().as_secs_f32() < 3.0 {
            self.window = Instant::now();
            return;
        }
        self.frames += 1;
        let seconds = self.window.elapsed().as_secs_f64();
        if seconds >= 10.0 && self.runs.len() < 3 {
            let fps = self.frames as f64 / seconds;
            self.runs.push(fps);
            println!("Track run {}: {:.1} fps, {} frames in {:.1} s", self.runs.len(), fps, self.frames, seconds);
            let [w, h] = [ctx.renderer.size().0, ctx.renderer.size().1];
            if self.runs.len() == 3 {
                let mut sorted = self.runs.clone();
                sorted.sort_by(f64::total_cmp);
                println!("Two moving cars, {w} x {h}: {:.1} fps median. Top speeds {:.1}/{:.1} km/h.", sorted[1], self.top[0], self.top[1]);
            }
            ctx.renderer.screenshot(self.dir.join(format!("track-{}.bmp", self.runs.len())));
            self.window = Instant::now();
            self.frames = 0;
        }
        if self.runs.len() == 3 && (laps > 0 || self.start.elapsed().as_secs_f32() >= 110.0) {
            ctx.renderer.screenshot(self.dir.join("track-finish.bmp"));
            let last = last.map_or_else(|| "--".to_owned(), |t| format!("{t:.3} s"));
            println!("Completed timed laps: {laps}. Last {last}. Top speeds {:.1}/{:.1} km/h.", self.top[0], self.top[1]);
            ctx.quit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lap_needs_ordered_sectors_and_compares_at_the_same_distance() {
        let mut lap = LapClock::default();
        let length = 200.0;
        lap.update(190.0, 0.0, 0.0, length);
        for i in 1..=22 {
            lap.update((190.0 + i as f32 * 10.0) % length, 0.0, i as f32, length);
        }
        assert_eq!(lap.laps, 1);
        assert!((lap.gap(10.0, 22.0).unwrap()).abs() < 0.0001);
        lap.update(20.0, 40.0, 23.0, length);
        assert!(lap.gap(20.0, 23.0).is_none());
        lap.reset();
        assert_eq!(lap.laps, 1);
        assert!(lap.start.is_none());
    }

    #[test]
    fn circuit_has_room_to_accelerate_and_brake() {
        let course = Course::new();
        assert!((1800.0..2200.0).contains(&course.length), "{}", course.length);
        assert!((0..50).all(|i| course.at(i as f32 * 10.0).curvature == 0.0));
        assert!(course.points.iter().any(|p| p.curvature.abs() > 1.0 / 28.0));
    }
}
