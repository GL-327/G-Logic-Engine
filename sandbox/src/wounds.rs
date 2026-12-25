//! `--wounds <dir>`: a person for each kind of wound, with a close picture the moment it's made and another once
//! they've reacted to it, and how long each took to work out.

use crate::CLOTHES;
use glengine::glam::{Quat, Vec3};
use glengine::physics::{Body, Shape};
use glengine::render::{Material, Surface};
use glengine::*;
use std::path::PathBuf;
use std::time::Instant;

const START: Vec3 = Vec3::new(60.0, 0.0, 60.0);

#[derive(Clone, Copy)]
pub enum Wound {
    /// A blade's edge from here to there, half as long as this, along this.
    Blade(Vec3, Vec3, f32, Vec3, f32),
    /// The same edge swung with this many joules in it, then the force: it gets as far as those take it.
    Swing(Vec3, Vec3, f32, Vec3, f32, f32),
    /// An edge lying on them from here to there, pushed that way with this many N on each millimeter of it.
    Press(Vec3, Vec3, Vec3, f32),
    /// The same swing landed this many times, as someone hacking at one place does.
    Hack(Vec3, Vec3, f32, Vec3, f32, f32, usize),
    /// Cut right through from side to side this many times, at even heights from the shins to the eyes.
    Slices(usize),
    Round(&'static Round, Vec3, Vec3),
    Ball(Vec3, f32, f32),
    /// A sledgehammer's 4.5 kg head coming face first from here at this many m/s.
    Hammer(Vec3, Vec3),
    Blast(f32, Vec3),
}

/// What it's called, what it is, what to look at and from which way, and whether they're dressed.
pub type Case = (&'static str, Wound, Vec3, Vec3, bool);

pub fn cases() -> Vec<Case> {
    let v = Vec3::new;
    let front = v(0.1, 0.05, 0.6);
    vec![
        ("gash_thigh", Wound::Blade(v(0.12, 0.72, 0.3), v(0.12, 0.7, 0.055), 0.12, v(1.0, 0.1, 0.0), 12.0), v(0.09, 0.7, 0.08), front, false),
        ("gash_chest", Wound::Blade(v(0.0, 1.45, 0.4), v(0.0, 1.2, 0.1), 0.14, v(1.0, 0.3, 0.0), 14.0), v(0.0, 1.3, 0.1), front, false),
        ("gash_belly", Wound::Blade(v(0.0, 1.1, 0.4), v(0.0, 1.1, 0.02), 0.13, v(1.0, 0.0, 0.0), 20.0), v(0.0, 1.1, 0.1), front, false),
        ("arm_off", Wound::Blade(v(0.5, 1.3, 0.0), v(0.05, 1.28, 0.0), 0.2, Vec3::Z, 80.0), v(0.18, 1.3, 0.0), v(0.55, 0.25, 0.4), false),
        ("leg_off", Wound::Blade(v(0.4, 0.72, 0.05), v(0.0, 0.66, 0.05), 0.2, Vec3::Z, 120.0), v(0.12, 0.65, 0.0), v(0.5, 0.2, 0.5), false),
        ("head_off", Wound::Blade(v(0.4, 1.5, 0.0), v(-0.4, 1.49, 0.0), 0.2, Vec3::Z, 120.0), v(0.0, 1.5, 0.0), v(0.1, 0.35, 0.6), false),
        ("fingers_off", Wound::Blade(v(0.34, 0.752, 0.02), v(0.165, 0.752, 0.02), 0.026, Vec3::Z, 25.0), v(0.2, 0.78, 0.02), v(0.3, 0.0, 0.12), false),
        ("toes_off", Wound::Blade(v(0.08, 0.3, 0.16), v(0.08, -0.02, 0.16), 0.05, Vec3::X, 25.0), v(0.09, 0.02, 0.15), v(0.05, 0.25, 0.25), false),
        ("9mm_chest", Wound::Round(&R9MM, v(0.06, 1.3, 3.0), v(0.06, 1.3, 0.0)), v(0.06, 1.3, 0.1), v(0.05, 0.05, 0.4), false),
        ("556_torso", Wound::Round(&R556, v(0.0, 1.3, 2.0), v(0.0, 1.3, 0.0)), v(0.0, 1.3, 0.1), v(0.05, 0.05, 0.4), false),
        ("556_thigh", Wound::Round(&R556, v(0.02, 0.7, 3.0), v(0.06, 0.7, 0.0)), v(0.09, 0.7, 0.0), v(0.1, 0.1, -0.5), false),
        ("308_head", Wound::Round(&R762X51, v(0.0, 1.66, 3.0), v(0.0, 1.66, 0.0)), v(0.0, 1.64, 0.0), v(0.45, 0.2, 0.4), false),
        ("9mm_head", Wound::Round(&R9MM, v(0.0, 1.68, 3.0), v(0.0, 1.67, 0.0)), v(0.0, 1.65, 0.05), v(0.12, 0.05, 0.4), false),
        ("9mm_hand", Wound::Round(&R9MM, v(0.5, 0.75, 0.012), v(0.2, 0.75, 0.012)), v(0.2, 0.78, 0.02), v(0.3, 0.0, 0.12), false),
        ("ball_shin", Wound::Ball(v(0.09, 0.3, 1.0), 0.05, 30.0), v(0.09, 0.32, 0.0), front, false),
        ("ball_belly", Wound::Ball(v(0.0, 1.12, 1.5), 0.06, 130.0), v(0.0, 1.1, 0.0), v(0.5, 0.3, 0.9), false),
        ("ball_thigh", Wound::Ball(v(-0.09, 0.72, 1.5), 0.055, 150.0), v(-0.05, 0.7, 0.0), v(0.1, 0.2, 1.1), false),
        ("50_forearm", Wound::Round(&R50BMG, v(0.235, 1.02, 3.0), v(0.235, 1.02, 0.0)), v(0.23, 1.0, 0.0), v(0.3, 0.1, 0.5), false),
        ("ball_head", Wound::Ball(v(0.02, 1.64, 1.5), 0.05, 60.0), v(0.0, 1.6, 0.0), v(0.4, 0.2, 0.7), false),
        ("blast", Wound::Blast(0.4, v(0.3, 0.1, 0.5)), v(0.0, 0.7, 0.0), v(0.8, 0.9, 1.8), false),
        // what ought to make a mess: rifles and a shotgun at a head, a shotgun at a chest across a room, the .50 at an arm
        // and through a trunk, a sledgehammer swung at a head from the side, and 5 kg of TNT a pace and a half away
        ("556_head", Wound::Round(&R556, v(0.0, 1.66, 3.0), v(0.0, 1.66, 0.0)), v(0.0, 1.64, 0.0), v(0.45, 0.2, 0.4), false),
        ("buckshot_head", Wound::Round(&BUCKSHOT, v(0.02, 1.64, 0.6), v(0.01, 1.65, 0.0)), v(0.0, 1.64, 0.0), v(0.45, 0.2, 0.4), false),
        ("buckshot_chest", Wound::Round(&BUCKSHOT, v(0.0, 1.32, 2.1), v(0.0, 1.32, 0.0)), v(0.0, 1.3, 0.1), front, false),
        ("50_arm", Wound::Round(&R50BMG, v(0.19, 1.24, 3.0), v(0.19, 1.24, 0.0)), v(0.19, 1.24, 0.0), v(0.5, 0.2, 0.5), false),
        ("50_belly", Wound::Round(&R50BMG, v(0.04, 1.12, 3.0), v(0.04, 1.12, 0.0)), v(0.0, 1.12, 0.0), v(0.3, 0.2, 0.7), false),
        ("sledge_head", Wound::Hammer(v(0.6, 1.72, 0.05), v(-16.0, -2.0, 0.0)), v(0.0, 1.64, 0.0), v(0.45, 0.2, 0.4), false),
        ("blast_near", Wound::Blast(5.0, v(0.4, 0.4, 1.4)), v(0.0, 0.9, 0.0), v(0.8, 0.9, 1.8), false),
        ("gash_dressed", Wound::Blade(v(0.0, 1.45, 0.4), v(0.0, 1.2, 0.09), 0.14, v(1.0, 0.3, 0.0), 16.0), v(0.0, 1.3, 0.1), front, true),
        ("throat_cut", Wound::Blade(v(0.035, 1.5, 0.3), v(0.035, 1.5, 0.0), 0.05, v(1.0, 0.0, 0.0), 9.0), v(0.03, 1.5, 0.05), v(0.9, 0.1, 0.9), false),
        ("wrist_cut", Wound::Blade(v(0.4, 0.93, 0.0), v(0.19, 0.93, 0.0), 0.04, v(0.0, 0.0, 1.0), 5.0), v(0.2, 0.93, 0.0), v(0.5, 0.1, 0.7), false),
        ("groin_stab", Wound::Blade(v(0.078, 0.82, 0.3), v(0.078, 0.82, 0.02), 0.012, v(0.0, 1.0, 0.0), 10.0), v(0.08, 0.8, 0.05), v(0.9, 0.0, 0.8), false),
        // in a room (see `room`), looked at from where the wall and the floor in front of them both show
        ("throat_room", Wound::Blade(v(0.035, 1.5, 0.3), v(0.035, 1.5, 0.0), 0.05, v(1.0, 0.0, 0.0), 9.0), v(0.0, 1.1, 0.45), v(1.9, 0.5, -1.2), false),
        ("groin_room", Wound::Blade(v(0.078, 0.82, 0.3), v(0.078, 0.82, 0.02), 0.012, v(0.0, 1.0, 0.0), 10.0), v(0.0, 0.7, 0.45), v(1.9, 0.6, -1.2), false),
        ("head_room", Wound::Round(&R9MM, v(0.0, 1.68, -3.0), v(0.0, 1.67, 0.0)), v(0.0, 1.3, 0.45), v(1.9, 0.4, -1.2), false),
        ("throat_far", Wound::Blade(v(0.035, 1.5, 0.3), v(0.035, 1.5, 0.0), 0.05, v(1.0, 0.0, 0.0), 9.0), v(0.0, 1.0, 0.5), v(5.0, 0.3, 0.3), false),
        // on a shop's floor (see `vinyl`), pale and smooth, for how blood lies on one
        ("leg_off_vinyl", Wound::Blade(v(0.4, 0.72, 0.05), v(0.0, 0.66, 0.05), 0.2, Vec3::Z, 120.0), v(0.12, 0.65, 0.0), v(0.5, 0.2, 0.5), false),
        ("throat_vinyl", Wound::Blade(v(0.035, 1.5, 0.3), v(0.035, 1.5, 0.0), 0.05, v(1.0, 0.0, 0.0), 9.0), v(0.03, 1.5, 0.05), v(0.9, 0.1, 0.9), true),
        ("556_vinyl", Wound::Round(&R556, v(0.0, 1.3, 2.0), v(0.0, 1.3, 0.0)), v(0.0, 1.3, 0.1), v(0.05, 0.05, 0.4), true),
        // the same edge at the same thigh with more and more behind it; the second is drawn along itself as it lands
        ("blade_tap", Wound::Swing(v(0.12, 0.72, 0.3), v(0.12, 0.7, 0.0), 0.12, v(1.0, 0.1, 0.0), 1.0, 3.0), v(0.09, 0.7, 0.08), front, false),
        ("blade_draw", Wound::Swing(v(-0.1, 0.72, 0.3), v(0.3, 0.7, 0.0), 0.12, v(1.0, 0.1, 0.0), 4.0, 6.0), v(0.09, 0.7, 0.08), front, false),
        ("blade_slash", Wound::Swing(v(0.12, 0.72, 0.3), v(0.12, 0.7, 0.0), 0.12, v(1.0, 0.1, 0.0), 40.0, 25.0), v(0.09, 0.7, 0.08), front, false),
        // a knife's edge drawn down the front of the trunk with 3 to 30 N on the centimeter of it that
        // bears: drawn, each counts three times over
        ("knife_3n", Wound::Press(v(0.1, 1.25, 0.11), v(0.1, 1.09, 0.11), Vec3::NEG_Z, 0.9), v(0.1, 1.17, 0.1), front, false),
        ("knife_10n", Wound::Press(v(0.1, 1.25, 0.11), v(0.1, 1.09, 0.11), Vec3::NEG_Z, 3.0), v(0.1, 1.17, 0.1), front, false),
        ("knife_11n", Wound::Press(v(0.1, 1.25, 0.11), v(0.1, 1.09, 0.11), Vec3::NEG_Z, 3.3), v(0.1, 1.17, 0.1), front, false),
        ("knife_12n", Wound::Press(v(0.1, 1.25, 0.11), v(0.1, 1.09, 0.11), Vec3::NEG_Z, 3.75), v(0.1, 1.17, 0.1), front, false),
        ("knife_15n", Wound::Press(v(0.1, 1.25, 0.11), v(0.1, 1.09, 0.11), Vec3::NEG_Z, 4.5), v(0.1, 1.17, 0.1), front, false),
        ("knife_30n", Wound::Press(v(0.1, 1.25, 0.11), v(0.1, 1.09, 0.11), Vec3::NEG_Z, 9.0), v(0.1, 1.17, 0.1), front, false),
        // a sword's full swing landed again and again where a player aims, on someone dressed, until it's through;
        // and a head cut in half across and down the middle: no piece may be left an empty shell
        ("head_hacked", Wound::Hack(v(0.35, 1.9, 0.0), v(-0.2, 1.5, 0.0), 0.2, Vec3::Z, 250.0, 120.0, 4), v(0.0, 1.62, 0.0), v(0.1, 0.35, 0.6), true),
        ("neck_through", Wound::Hack(v(0.4, 1.5, 0.0), v(-0.4, 1.49, 0.0), 0.2, Vec3::Z, 250.0, 120.0, 12), v(0.0, 1.5, 0.0), v(0.1, 0.35, 0.6), true),
        ("jaw_through", Wound::Hack(v(0.4, 1.58, 0.02), v(-0.4, 1.56, 0.02), 0.2, Vec3::Z, 250.0, 120.0, 12), v(0.0, 1.57, 0.0), v(0.1, 0.35, 0.6), true),
        ("chest_through", Wound::Blade(v(0.5, 1.36, 0.0), v(-0.5, 1.35, 0.0), 0.25, Vec3::Z, 400.0), v(0.0, 1.36, 0.0), v(0.1, 0.35, 0.6), true),
        ("waist_through", Wound::Blade(v(0.5, 1.1, 0.0), v(-0.5, 1.09, 0.0), 0.25, Vec3::Z, 400.0), v(0.0, 1.1, 0.0), v(0.1, 0.35, 0.6), true),
        ("shoulder_down", Wound::Blade(v(0.12, 1.75, 0.0), v(0.3, 1.1, 0.0), 0.25, Vec3::Z, 400.0), v(0.1, 1.4, 0.0), v(0.1, 0.35, 0.6), true),
        ("sliced_12", Wound::Slices(12), v(0.0, 1.0, 0.0), v(0.6, 0.8, 2.2), true),
        ("head_halved", Wound::Blade(v(0.4, 1.66, 0.0), v(-0.4, 1.65, 0.0), 0.2, Vec3::Z, 400.0), v(0.0, 1.66, 0.0), v(0.1, 0.35, 0.6), true),
        ("head_cleft", Wound::Blade(v(0.0, 2.0, 0.0), v(0.0, 1.45, 0.0), 0.2, Vec3::Z, 400.0), v(0.0, 1.66, 0.0), v(0.1, 0.35, 0.6), true),
        ("blade_chop", Wound::Swing(v(0.12, 0.72, 0.3), v(0.12, 0.7, 0.0), 0.12, v(1.0, 0.1, 0.0), 250.0, 120.0), v(0.09, 0.7, 0.08), front, false),
        // on a woman (see `build_of`): an edge drawn down through her left breast, and a 9 mm through it into the chest
        ("breast_slash", Wound::Blade(v(0.1, 1.34, 0.15), v(0.1, 1.19, 0.07), 0.06, Vec3::X, 14.0), v(0.1, 1.26, 0.12), front, false),
        ("breast_9mm", Wound::Round(&R9MM, v(0.1, 1.26, 3.0), v(0.1, 1.26, 0.0)), v(0.1, 1.26, 0.12), v(0.05, 0.05, 0.4), false),
        // a 9 mm into the genitals from in front, a man's and a woman's
        ("groin_9mm_man", Wound::Round(&R9MM, v(0.012, 0.84, 3.0), v(0.012, 0.84, 0.0)), v(0.0, 0.84, 0.07), v(0.12, 0.05, 0.45), false),
        ("groin_9mm_woman", Wound::Round(&R9MM, v(0.0, 0.885, 3.0), v(0.0, 0.885, 0.0)), v(0.0, 0.87, 0.06), v(0.12, 0.05, 0.45), false),
    ]
}

/// Who stands for a case: the man everyone was, unless it's one of those made for a woman's body or for genitals.
fn build_of(name: &str) -> Build {
    let woman = Build { sex: Sex::Female, genitals: true, ..Build::MAN };
    match name {
        "breast_slash" | "breast_9mm" | "groin_9mm_woman" => woman,
        "groin_9mm_man" => Build { genitals: true, ..Build::MAN },
        _ => Build::MAN,
    }
}

/// A pale floor under them and a plastered wall across the way they face, to catch what leaves them. The floor
/// is all but level with the ground, so the wound lands where it does outdoors.
pub fn room(ctx: &mut Context, at: Vec3, turn: Quat) {
    let plaster = Material { color: Vec3::new(0.8, 0.78, 0.72), ..Material::CONCRETE };
    let slab = |half: Vec3, middle: Vec3| Body::new_static(Shape::cuboid(half)).with_position(at + turn * middle).with_rotation(turn);
    ctx.spawn(slab(Vec3::new(2.2, 0.05, 2.2), Vec3::new(0.0, -0.04, 0.3)), Material::CONCRETE);
    ctx.spawn(slab(Vec3::new(2.2, 1.3, 0.1), Vec3::new(0.0, 1.3, 1.0)), plaster);
}

/// A shop's floor under them: smooth cream sheet vinyl.
pub fn vinyl(ctx: &mut Context, at: Vec3) {
    let sheet = Material::new(Vec3::new(0.76, 0.72, 0.62), 0.35, 0.0, Surface::Plain);
    ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(6.0, 0.05, 6.0))).with_position(at - Vec3::Y * 0.045), sheet);
}

/// Which way a room's person faces: away from the sun, so it lights the wall in front of them.
pub const ROOM_YAW: f32 = -std::f32::consts::FRAC_PI_2;

/// The ones to pick from in the game: those staged in a room need it built round them.
pub fn names() -> impl Iterator<Item = &'static str> {
    cases().into_iter().map(|case| case.0).filter(|name| !indoors(name))
}

pub fn indoors(name: &str) -> bool {
    name.ends_with("_room") || name.ends_with("_far")
}

/// The person for the case called `name`, 1.75 m tall, as the cases are placed for.
pub fn stand(ctx: &mut Context, name: &str, at: Vec3, yaw: f32, dressed: bool) {
    let build = build_of(name);
    let person = if build == Build::MAN { spawn_human(ctx, at, yaw, 1.75, 75.0) } else { spawn_built(ctx, at, yaw, 1.75, build.mass(1.75), build) };
    if dressed {
        dress(ctx, person, &CLOTHES);
    }
}

impl Wound {
    pub fn apply(self, ctx: &mut Context, at: Vec3, turn: Quat, paced: bool) {
        let place = |p: Vec3| at + turn * p;
        match self {
            Self::Blade(a, b, half, along, force) => {
                let across = turn * along.normalize() * half;
                let edge = |p| [place(p) - across, place(p) + across];
                // taken a step at a time, as a swing is
                for step in 0..5 {
                    let point = |k: usize| a.lerp(b, k as f32 / 5.0);
                    if !ctx.slash(edge(point(step)), edge(point(step + 1)), force) {
                        break;
                    }
                }
            }
            Self::Swing(a, b, half, along, joules, force) => {
                let across = turn * along.normalize() * half;
                ctx.chop([place(a) - across, place(a) + across], [place(b) - across, place(b) + across], joules, force);
            }
            Self::Press(a, b, toward, per_mm) => {
                ctx.press_edge([place(a), place(b)], turn * toward, per_mm);
            }
            Self::Hack(a, b, half, along, joules, force, times) => {
                let across = turn * along.normalize() * half;
                for _ in 0..times {
                    ctx.chop([place(a) - across, place(a) + across], [place(b) - across, place(b) + across], joules, force);
                }
            }
            Self::Slices(count) => {
                for k in 0..count {
                    let y = 0.3 + 1.35 * k as f32 / (count - 1).max(1) as f32;
                    let across = turn * Vec3::Z * 0.4;
                    let (a, b) = (place(Vec3::new(0.6, y, 0.0)), place(Vec3::new(-0.6, y - 0.01, 0.0)));
                    for step in 0..5 {
                        let point = |i: usize| a.lerp(b, i as f32 / 5.0);
                        if !ctx.slash([point(step) - across, point(step) + across], [point(step + 1) - across, point(step + 1) + across], 400.0) {
                            break;
                        }
                    }
                }
            }
            Self::Round(round, from, to) => {
                let muzzle = place(from);
                ctx.fire(round, muzzle, place(to) - muzzle, 1.0);
            }
            Self::Ball(p, radius, speed) => {
                let ball = Body::new_dynamic(Shape::sphere(radius), 7640.0).with_position(place(p)).with_velocity(turn * Vec3::NEG_Z * speed);
                ctx.spawn(ball, Material::STEEL);
            }
            Self::Hammer(p, velocity) => {
                let velocity = turn * velocity;
                let half = Vec3::new(0.0375, 0.0375, 0.11);
                let head = Body::new_dynamic(Shape::cuboid(half), 4.5 / (8.0 * half.element_product())).with_position(place(p)).with_velocity(velocity).with_rotation(Quat::from_rotation_arc(Vec3::Z, velocity.normalize()));
                ctx.spawn(head, Material::STEEL);
            }
            Self::Blast(charge, p) if paced => ctx.queue_explosion(place(p), charge),
            Self::Blast(charge, p) => ctx.explode(place(p), charge),
        }
    }
}

pub struct PendingWound {
    wound: Wound,
    at: Vec3,
    turn: Quat,
    frames: usize,
}

impl PendingWound {
    pub fn spawn(ctx: &mut Context, name: &str, at: Vec3, yaw: f32) -> Option<Self> {
        let (_, wound, _, _, dressed) = cases().into_iter().find(|case| case.0 == name)?;
        stand(ctx, name, at, yaw, dressed);
        Some(Self { wound, at, turn: Quat::from_rotation_y(yaw), frames: 8 })
    }

    pub fn update(&mut self, ctx: &mut Context) -> bool {
        self.frames -= 1;
        if self.frames == 0 {
            self.wound.apply(ctx, self.at, self.turn, true);
            return false;
        }
        true
    }
}

pub struct Wounds {
    pub dir: PathBuf,
    pub only: Option<String>,
    pub frame: usize,
    /// Each part of them, where the wound is from it and which way that faces, nearest first: the nearest may go
    /// to pieces.
    pub hurt: Vec<(ObjectId, Vec3, Vec3)>,
}

impl Wounds {
    pub fn update(&mut self, ctx: &mut Context) -> bool {
        // on its own, one's watched until they've come to rest
        let frames = if self.only.is_some() { 320 } else { 75 };
        let cases: Vec<Case> = cases().into_iter().filter(|c| self.only.as_ref().is_none_or(|only| c.0.contains(only.as_str()))).collect();
        let (i, beat) = (self.frame / frames, self.frame % frames);
        let Some(&(name, wound, look, from, dressed)) = cases.get(i) else {
            println!("{}", ctx.timings.report());
            return false;
        };
        self.frame += 1;
        let at = START + Vec3::X * 4.0 * i as f32;
        // in a room the view stays where it is, on the wall and the floor
        let indoors = indoors(name);
        let yaw = if indoors { ROOM_YAW } else { 0.0 };
        let turn = Quat::from_rotation_y(yaw);
        let (look, from) = (turn * look, turn * from);
        match beat {
            0 => {
                if indoors {
                    room(ctx, at, turn);
                }
                if name.ends_with("_vinyl") {
                    vinyl(ctx, at);
                }
                stand(ctx, name, at, yaw, dressed);
                crate::look_at(ctx, at + look + from, at + look);
                ctx.camera.fov_y = 0.7;
            }
            8 => {
                // the one stood here: others may have come along since
                let middle_of = |h: &&Human| ctx.objects.get(h.parts[0]).and_then(|o| ctx.world.body(o.body?)).map_or(f32::MAX, |b| b.position.distance(at));
                let parts = ctx.humans.iter().min_by(|a, b| middle_of(a).total_cmp(&middle_of(b))).map_or(Vec::new(), |h| h.parts.clone());
                let from_part = |id: ObjectId| {
                    let body = ctx.world.body(ctx.objects.get(id)?.body?)?;
                    Some((id, body.to_local(at + look), body.rotation.inverse() * from))
                };
                self.hurt = parts.into_iter().filter_map(from_part).collect();
                self.hurt.sort_by(|a, b| a.1.length().total_cmp(&b.1.length()));
                let start = Instant::now();
                wound.apply(ctx, at, turn, false);
                println!("{name}: {:.1} ms", start.elapsed().as_secs_f32() * 1e3);
            }
            4 if matches!(wound, Wound::Ball(..) | Wound::Hammer(..)) => ctx.renderer.screenshot(self.dir.join(format!("{i:02}_{name}_0.bmp"))),
            11 => ctx.renderer.screenshot(self.dir.join(format!("{i:02}_{name}_a.bmp"))),
            10 | 13 | 32 => ctx.renderer.screenshot(self.dir.join(format!("{i:02}_{name}_s{beat}.bmp"))),
            // watched alone, a few more of the spurts and of what they leave
            16 | 20 | 26 | 44 | 56 | 120 | 200 if self.only.is_some() => ctx.renderer.screenshot(self.dir.join(format!("{i:02}_{name}_s{beat}.bmp"))),
            67 | 305 if !indoors => {
                let now = |&(part, spot, out): &(ObjectId, Vec3, Vec3)| {
                    let body = ctx.world.body(ctx.objects.get(part)?.body?)?;
                    Some((body.to_world(spot), body.rotation * out.normalize()))
                };
                if let Some((spot, out)) = self.hurt.iter().find_map(now) {
                    // from the way it was looked at before if that's clear, else the nearest way round that is: lying
                    // down, that way may be into the ground or through an arm
                    let mut ways: Vec<Vec3> = (0..24)
                        .map(|k| {
                            let y = (k as f32 + 0.5) / 24.0;
                            let around = k as f32 * 2.399_963;
                            Vec3::new((1.0 - y * y).sqrt() * around.cos(), y, (1.0 - y * y).sqrt() * around.sin())
                        })
                        .collect();
                    ways.sort_by(|a, b| b.dot(out).total_cmp(&a.dot(out)));
                    let clear = |way: &&Vec3| (spot + **way * 0.6).y > 0.15 && ctx.world.raycast(spot + **way * 0.04, **way, 0.56).is_none();
                    let way = [out].iter().chain(&ways).find(clear).copied().unwrap_or(Vec3::Y);
                    crate::look_at(ctx, spot + way * 0.6, spot);
                }
            }
            70 => ctx.renderer.screenshot(self.dir.join(format!("{i:02}_{name}_near.bmp"))),
            308 => ctx.renderer.screenshot(self.dir.join(format!("{i:02}_{name}_near2.bmp"))),
            71 => {
                if let Some(person) = self.hurt.first().and_then(|first| ctx.humans.iter().find(|h| h.parts.contains(&first.0))) {
                    println!("    {} pieces; {}", person.parts.len(), person.injury_report().join(", "));
                }
            }
            72 | 315 if !indoors => {
                // wherever they've got to by now
                let all: Vec<Vec3> = self.hurt.iter().filter_map(|h| ctx.objects.get(h.0).and_then(|o| ctx.world.body(o.body?)).map(|b| b.position)).collect();
                let middle = if all.is_empty() { at } else { all.iter().sum::<Vec3>() / all.len() as f32 };
                crate::look_at(ctx, middle + Vec3::new(0.7, 1.2, 1.6), middle);
            }
            74 => ctx.renderer.screenshot(self.dir.join(format!("{i:02}_{name}_b.bmp"))),
            317 => ctx.renderer.screenshot(self.dir.join(format!("{i:02}_{name}_c.bmp"))),
            _ => {}
        }
        true
    }
}
