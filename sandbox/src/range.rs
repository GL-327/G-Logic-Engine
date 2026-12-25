//! `--range <dir>`: every gun fired at a row of targets, with what each shot did printed as a table and
//! close-ups of what it left.

use glengine::glam::Vec3;
use glengine::physics::{Body, Shape};
use glengine::render::{Material, Surface};
use glengine::*;

/// Where the first target stands, out past the park; the row runs along +X and is shot from +Z.
const START: Vec3 = Vec3::new(40.0, 0.0, -20.0);
const APART: f32 = 1.6;
const SHOOT_FROM: f32 = 6.0;
/// Whose hole is looked at close up.
const CLOSE_UP: usize = 5;

/// Name, half thickness (m), density, what it's made of, how it looks and breaks.
type Target = (&'static str, f32, f32, Substance, Material, Option<Destructible>);

fn targets() -> Vec<Target> {
    let pine = Material::new(Vec3::new(0.62, 0.46, 0.28), 0.75, 0.0, Surface::Plain);
    let plaster = Material::new(Vec3::new(0.86, 0.84, 0.79), 0.95, 0.0, Surface::Plain);
    let wood = Destructible { toughness: 900.0, ..Destructible::wood() };
    let board = Destructible { inner: plaster.broken(), toughness: 900.0, strength: 1.0e6, ..Destructible::concrete() };
    let solid = |inner: Material| Destructible { inner: inner.broken(), toughness: 5000.0, ..Destructible::concrete() };
    vec![
        ("plasterboard 12.5 mm", 0.00625, 700.0, Substance::Plaster, plaster, Some(board)),
        ("pine 50 mm", 0.025, 500.0, Substance::Wood, pine, Some(wood)),
        ("pine 300 mm", 0.15, 500.0, Substance::Wood, pine, Some(wood)),
        ("brick 102 mm", 0.051, 1900.0, Substance::Brick, BRICK, Some(solid(BRICK))),
        ("stone 500 mm", 0.25, 2300.0, Substance::Stone, HAM_STONE, Some(solid(HAM_STONE))),
        ("car door, 0.8 mm steel", 0.0004, 7850.0, Substance::Steel, CAR_PAINT, None),
        ("steel 6 mm", 0.003, 7850.0, Substance::Steel, Material::STEEL, None),
        ("steel 20 mm", 0.01, 7850.0, Substance::Steel, Material::STEEL, None),
    ]
}

pub struct Range {
    stage: usize,
    /// The record each gun's shot at each target got.
    shots: Vec<(usize, usize, usize)>,
}

impl Range {
    pub fn build(ctx: &mut Context) -> Range {
        for (i, (_, half, density, substance, material, destructible)) in targets().into_iter().enumerate() {
            let at = START + Vec3::X * APART * i as f32 + Vec3::Y * 0.9;
            let body = Body::new_static(Shape::cuboid(Vec3::new(0.6, 0.9, half))).with_density(density).with_position(at);
            let id = match destructible {
                Some(d) => ctx.spawn_destructible(body, material, d),
                None => ctx.spawn(body, material),
            };
            ctx.objects.get_mut(id).unwrap().substance = Some(substance);
        }
        Range { stage: 0, shots: Vec::new() }
    }

    /// Returns whether there's more to do. Looks at each target in turn once every gun has been fired.
    pub fn update(&mut self, ctx: &mut Context, dir: &std::path::Path) -> bool {
        const PER_GUN: f32 = 0.15;
        let guns = GUNS.len();
        if ctx.time < 0.5 + self.stage as f32 * PER_GUN {
            return true;
        }
        let stage = self.stage;
        self.stage += 1;
        if stage < guns {
            for target in 0..targets().len() {
                let aim = START + Vec3::new(APART * target as f32 - 0.45 + 0.09 * stage as f32, 0.7 + 0.35 * (stage % 3) as f32, 0.0);
                let gun = &GUNS[stage];
                let muzzle = aim + Vec3::Z * SHOOT_FROM;
                self.shots.push((stage, target, ctx.pull_trigger(gun, muzzle, Vec3::NEG_Z, Vec3::ZERO)));
            }
            return true;
        }
        let view = stage - guns;
        // each target from the front, from behind, and close up both ways, then the cases
        let count = targets().len() * 4 + 1;
        if view.is_multiple_of(2) && view / 2 < count {
            let k = view / 2;
            let (target, side) = (k / 4, if k.is_multiple_of(2) { 1.0 } else { -1.0 });
            let at = START + Vec3::X * APART * target as f32 + Vec3::Y * 1.05;
            let (eye, look) = if k == count - 1 {
                let cases = START + Vec3::new(0.6, 0.0, SHOOT_FROM + 0.55);
                (cases + Vec3::new(0.0, 0.4, 0.5), cases)
            } else if k % 4 > 1 {
                let half = targets()[target].1;
                let left = START + Vec3::new(APART * target as f32 - 0.45 + 0.09 * CLOSE_UP as f32, 0.7 + 0.35 * (CLOSE_UP % 3) as f32, half * side);
                (left + Vec3::new(0.06, 0.05, 0.16 * side), left)
            } else {
                (at + Vec3::new(0.15 * side, 0.1, 1.15 * side), at)
            };
            crate::look_at(ctx, eye, look);
            return true;
        }
        if view / 2 < count {
            ctx.renderer.screenshot(dir.join(format!("range_{:02}.bmp", view / 2)));
            return true;
        }
        self.table(ctx);
        false
    }

    fn table(&self, ctx: &Context) {
        for (t, (name, ..)) in targets().iter().enumerate() {
            println!("{name}");
            for &(gun, _, shot) in self.shots.iter().filter(|s| s.1 == t) {
                let Some(record) = ctx.shots.get(shot) else { continue };
                let what = match record.legs.first() {
                    None => "missed".to_string(),
                    Some(leg) if leg.exit.is_some() => format!("through, {:.0} to {:.0} m/s", leg.speed_in, leg.speed_out),
                    Some(leg) => format!("stopped {:.0} mm in", leg.depth * 1e3),
                };
                println!("  {:<26}{what}, {:.1}x as wide", GUNS[gun].name, record.spread);
            }
        }
    }
}
