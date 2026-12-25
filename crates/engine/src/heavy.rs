//! The heavier things: a revolver, a sawn-off shotgun, a minigun, a crossbow, and the gadgets that go off: a rocket
//! launcher, a hand grenade and a plastic charge with its remote. The meshes of all of them, the flight of a rocket and
//! the fuse of a grenade are here; the guns are catalogue entries in `ballistics.rs` like the others.

use crate::ballistics::{Gun, Round};
use crate::context::{Context, ObjectId};
use crate::items::Item;
use crate::meshing::{hull_mesh, rounded_box, tube};
use crate::puffs::Stuff;
use glam::{Quat, Vec3, Vec4};
use glengine_physics::{Body, BodyHandle, Hull, JointDesc, Rng, Shape};
use glengine_render::{Material, MeshData, Particle, PointLight, Surface};

const GUNMETAL: Material = Material::new(Vec3::new(0.06, 0.06, 0.07), 0.38, 0.85, Surface::Metal);
const BLUED: Material = Material::new(Vec3::new(0.03, 0.035, 0.05), 0.3, 0.9, Surface::Metal);
const STEEL: Material = Material::new(Vec3::new(0.6, 0.6, 0.62), 0.28, 1.0, Surface::Metal);
const POLYMER: Material = Material::new(Vec3::new(0.045, 0.045, 0.05), 0.65, 0.0, Surface::Plain);
const WALNUT: Material = Material::new(Vec3::new(0.21, 0.11, 0.055), 0.5, 0.0, Surface::Wood);
const OLIVE: Material = Material::new(Vec3::new(0.15, 0.18, 0.08), 0.6, 0.0, Surface::Plain);
const DRAB: Material = Material::new(Vec3::new(0.2, 0.23, 0.12), 0.7, 0.0, Surface::Metal);
const BRASS: Material = Material::new(Vec3::new(0.65, 0.48, 0.2), 0.3, 1.0, Surface::Metal);
const PUTTY: Material = Material::new(Vec3::new(0.78, 0.76, 0.66), 0.75, 0.0, Surface::Plain);
const CARBON: Material = Material::new(Vec3::new(0.02, 0.02, 0.025), 0.4, 0.0, Surface::Plain);
const FLETCH: Material = Material::new(Vec3::new(0.9, 0.35, 0.05), 0.6, 0.0, Surface::Plain);

fn rod(at: Vec3, from: f32, to: f32, r0: f32, r1: f32, sides: usize, material: Material) -> MeshData {
    tube(Vec3::new(at.x, at.y, from), Vec3::new(at.x, at.y, to), r0, r1, sides, material)
}

fn shifted(mut mesh: MeshData, by: Vec3) -> MeshData {
    for vertex in &mut mesh.vertices {
        vertex.position = (Vec3::from(vertex.position) + by).to_array();
        vertex.rest = vertex.position;
    }
    mesh
}

/// A raked wooden grip: a hull from the frame down and back.
fn grip(mesh: &mut MeshData, top: f32, drop: f32, wide: f32, back: f32, material: Material) {
    let v = Vec3::new;
    let points = [v(-wide, top, -0.045), v(wide, top, -0.045), v(-wide, top, 0.02), v(wide, top, 0.02), v(-wide * 0.9, top - drop, -0.045 - back), v(wide * 0.9, top - drop, -0.045 - back), v(-wide * 0.9, top - drop, -0.005 - back), v(wide * 0.9, top - drop, -0.005 - back)];
    if let Some(hull) = Hull::from_points(&points) {
        mesh.append(&hull_mesh(&hull, material, material));
    }
}

/// The meshes of the guns that are made here, and the box round each, or None for the others. The origin is where the right
/// hand goes and +Z along the barrels, with the bores 5.5 cm up.
pub(crate) fn gun_mesh(gun: &Gun) -> Option<(MeshData, Vec3, Vec3)> {
    let v = Vec3::new;
    let muzzle = gun.grip_to_muzzle;
    let mut mesh = MeshData::default();
    match gun.name {
        ".44 revolver" => {
            // a six inch barrel with its rib and the lug under it, a frame, a fluted cylinder, a hammer and a wooden grip
            mesh.append(&rod(v(0.0, 0.058, 0.0), 0.075, muzzle, 0.0112, 0.0112, 16, BLUED));
            mesh.append(&rounded_box(v(-0.005, 0.068, 0.075), v(0.005, 0.073, muzzle - 0.01), 0.001, BLUED));
            mesh.append(&rounded_box(v(-0.011, 0.028, 0.075), v(0.011, 0.048, muzzle - 0.05), 0.003, BLUED));
            mesh.append(&rounded_box(v(-0.015, 0.027, -0.06), v(0.015, 0.082, 0.04), 0.006, BLUED));
            mesh.append(&rod(v(0.0, 0.055, 0.0), 0.0, 0.075, 0.0245, 0.0245, 18, STEEL));
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0;
                mesh.append(&rod(v(a.cos() * 0.0135, 0.055 + a.sin() * 0.0135, 0.0), 0.073, 0.0765, 0.0043, 0.0043, 8, CARBON));
            }
            mesh.append(&rounded_box(v(-0.005, 0.078, -0.07), v(0.005, 0.105, -0.045), 0.002, BLUED));
            mesh.append(&rounded_box(v(-0.002, 0.082, muzzle - 0.012), v(0.002, 0.092, muzzle - 0.004), 0.0005, STEEL));
            mesh.append(&rounded_box(v(-0.0035, 0.025, -0.012), v(0.0035, 0.04, -0.004), 0.001, BLUED));
            mesh.append(&rounded_box(v(-0.006, 0.0, -0.002), v(0.006, 0.03, 0.002), 0.001, BLUED));
            mesh.append(&rounded_box(v(-0.006, 0.0, -0.002), v(0.006, 0.004, 0.065), 0.001, BLUED));
            mesh.append(&rounded_box(v(-0.006, 0.0, 0.06), v(0.006, 0.03, 0.066), 0.001, BLUED));
            grip(&mut mesh, 0.03, 0.115, 0.016, 0.03, WALNUT);
            Some((mesh, v(-0.03, -0.1, -0.1), v(0.03, 0.105, muzzle)))
        }
        "sawn-off shotgun" => {
            // two 30 cm barrels side by side with a rib between them, the forend under them, the break-open action and what's
            // left of the stock cut to a grip
            for side in [-0.0105, 0.0105] {
                mesh.append(&rod(v(side, 0.055, 0.0), 0.04, muzzle, 0.0105, 0.0105, 16, BLUED));
                mesh.append(&rod(v(side, 0.055, 0.0), muzzle - 0.004, muzzle + 0.0005, 0.0075, 0.0075, 12, CARBON));
            }
            mesh.append(&rounded_box(v(-0.004, 0.0655, 0.04), v(0.004, 0.0685, muzzle - 0.01), 0.001, STEEL));
            mesh.append(&rounded_box(v(-0.022, 0.035, 0.12), v(0.022, 0.05, muzzle - 0.09), 0.006, WALNUT));
            mesh.append(&rounded_box(v(-0.022, 0.03, -0.055), v(0.022, 0.082, 0.1), 0.006, STEEL));
            mesh.append(&rounded_box(v(-0.004, 0.082, -0.01), v(0.004, 0.092, 0.012), 0.001, STEEL));
            mesh.append(&rounded_box(v(-0.01, 0.075, -0.05), v(0.01, 0.087, -0.03), 0.003, STEEL));
            for z in [-0.002, 0.026] {
                mesh.append(&rounded_box(v(-0.0025, 0.012, z), v(0.0025, 0.032, z + 0.004), 0.001, STEEL));
            }
            grip(&mut mesh, 0.034, 0.12, 0.018, 0.045, WALNUT);
            Some((mesh, v(-0.03, -0.1, -0.12), v(0.03, 0.095, muzzle)))
        }
        "minigun" => {
            // six 56 cm barrels round a spindle, clamped in three places, in a housing with the motor behind it
            let axis = 0.055;
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0;
                let at = v(a.cos() * 0.031, axis + a.sin() * 0.031, 0.0);
                mesh.append(&rod(at, 0.14, muzzle, 0.0105, 0.0105, 12, BLUED));
                mesh.append(&rod(at, muzzle - 0.004, muzzle + 0.0005, 0.0075, 0.0075, 10, CARBON));
            }
            for z in [0.2, 0.45, muzzle - 0.03] {
                mesh.append(&rod(v(0.0, axis, 0.0), z, z + 0.028, 0.049, 0.049, 20, STEEL));
            }
            mesh.append(&rod(v(0.0, axis, 0.0), 0.14, muzzle - 0.01, 0.018, 0.018, 12, GUNMETAL));
            mesh.append(&rod(v(0.0, axis, 0.0), -0.12, 0.2, 0.062, 0.058, 22, DRAB));
            mesh.append(&rod(v(0.0, axis, 0.0), -0.4, -0.12, 0.07, 0.07, 22, DRAB));
            mesh.append(&rod(v(0.0, axis, 0.0), -0.42, -0.4, 0.05, 0.05, 20, STEEL));
            // the feed chute and the box of belted rounds on its side, the carry handle across the top, and the two grips
            mesh.append(&rounded_box(v(0.06, 0.0, -0.2), v(0.15, 0.1, -0.02), 0.006, DRAB));
            mesh.append(&rounded_box(v(-0.012, 0.13, -0.18), v(0.012, 0.145, 0.12), 0.005, STEEL));
            for z in [-0.18, 0.12] {
                mesh.append(&rod(v(0.0, 0.115, 0.0), z - 0.0, z + 0.0, 0.0, 0.0, 3, STEEL));
                mesh.append(&rounded_box(v(-0.01, 0.1, z - 0.008), v(0.01, 0.135, z + 0.008), 0.003, STEEL));
            }
            grip(&mut mesh, 0.0, 0.11, 0.02, 0.0, POLYMER);
            mesh.append(&rounded_box(v(-0.012, -0.004, 0.12), v(0.012, 0.014, 0.375), 0.003, GUNMETAL));
            mesh.append(&rounded_box(v(-0.02, -0.1, 0.35), v(0.02, 0.0, 0.375), 0.005, POLYMER));
            Some((mesh, v(-0.075, -0.12, -0.42), v(0.15, 0.15, muzzle)))
        }
        "crossbow" => {
            // a stock with a pistol grip, a rail along it with a bolt on it and the string drawn back to the latch, a prod across
            // the front with its two limbs swept back, a stirrup, and a scope
            mesh.append(&rounded_box(v(-0.02, 0.01, -0.3), v(0.02, 0.07, 0.3), 0.008, POLYMER));
            mesh.append(&rounded_box(v(-0.0135, 0.07, 0.0), v(0.0135, 0.088, muzzle), 0.003, STEEL));
            grip(&mut mesh, 0.012, 0.105, 0.015, 0.03, POLYMER);
            mesh.append(&rounded_box(v(-0.006, -0.015, 0.02), v(0.006, 0.012, 0.03), 0.002, STEEL));
            mesh.append(&rounded_box(v(-0.0025, 0.0, 0.05), v(0.0025, 0.01, 0.054), 0.0008, STEEL));
            for side in [-1.0, 1.0] {
                let limb = [v(side * 0.02, 0.07, muzzle - 0.04), v(side * 0.02, 0.09, muzzle - 0.04), v(side * 0.2, 0.07, muzzle - 0.06), v(side * 0.2, 0.09, muzzle - 0.06), v(side * 0.34, 0.075, muzzle - 0.12), v(side * 0.34, 0.088, muzzle - 0.12)];
                if let Some(hull) = Hull::from_points(&limb) {
                    mesh.append(&hull_mesh(&hull, CARBON, CARBON));
                }
                mesh.append(&tube(v(side * 0.34, 0.081, muzzle - 0.12), v(0.0, 0.081, 0.2), 0.0012, 0.0012, 4, STEEL));
            }
            mesh.append(&rounded_box(v(-0.03, 0.065, muzzle - 0.07), v(0.03, 0.095, muzzle - 0.01), 0.005, POLYMER));
            mesh.append(&tube(v(-0.06, 0.08, muzzle + 0.0), v(0.06, 0.08, muzzle + 0.0), 0.004, 0.004, 6, STEEL));
            mesh.append(&rod(v(0.0, 0.118, 0.0), 0.12, 0.34, 0.019, 0.019, 14, BLUED));
            mesh.append(&rounded_box(v(-0.008, 0.088, 0.2), v(0.008, 0.108, 0.23), 0.002, STEEL));
            // the bolt: a shaft, three vanes at the nock, and a point
            mesh.append(&rod(v(0.0, 0.094, 0.0), 0.2, muzzle + 0.02, 0.0043, 0.0043, 8, CARBON));
            mesh.append(&rod(v(0.0, 0.094, 0.0), muzzle + 0.02, muzzle + 0.05, 0.0043, 0.0005, 8, STEEL));
            for k in 0..3 {
                let turn = Quat::from_rotation_z(k as f32 * std::f32::consts::TAU / 3.0);
                let vane = [v(-0.0005, 0.004, 0.2), v(0.0005, 0.004, 0.2), v(-0.0005, 0.016, 0.205), v(0.0005, 0.016, 0.205), v(-0.0005, 0.004, 0.26), v(0.0005, 0.004, 0.26)].map(|p| turn * p + v(0.0, 0.094, 0.0));
                if let Some(hull) = Hull::from_points(&vane) {
                    mesh.append(&hull_mesh(&hull, FLETCH, FLETCH));
                }
            }
            Some((mesh, v(-0.34, -0.1, -0.3), v(0.34, 0.13, muzzle + 0.05)))
        }
        _ => None,
    }
}

/// The meshes of the gadgets here, with the box round each. The launcher has two, with its rocket in it and without.
pub(crate) fn launcher_mesh(muzzle: f32, loaded: bool) -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    let mut mesh = MeshData::default();
    let axis = 0.055;
    // a 40 mm tube of black steel under a wooden heat guard, flaring behind to the venturi, with a pistol grip, a trigger
    // guard, a front grip and a telescopic sight
    mesh.append(&rod(v(0.0, axis, 0.0), -0.3, muzzle, 0.0405, 0.0405, 24, BLUED));
    mesh.append(&rod(v(0.0, axis, 0.0), -0.45, -0.3, 0.072, 0.0405, 24, BLUED));
    mesh.append(&rod(v(0.0, axis, 0.0), 0.1, 0.5, 0.047, 0.047, 24, WALNUT));
    mesh.append(&rod(v(0.0, axis, 0.0), muzzle - 0.03, muzzle, 0.05, 0.0405, 24, BLUED));
    grip(&mut mesh, 0.012, 0.12, 0.016, 0.03, POLYMER);
    mesh.append(&rounded_box(v(-0.006, 0.0, 0.03), v(0.006, 0.014, 0.1), 0.002, BLUED));
    mesh.append(&rounded_box(v(-0.012, -0.1, 0.34), v(0.012, 0.0, 0.37), 0.004, POLYMER));
    mesh.append(&rounded_box(v(-0.032, axis + 0.028, 0.05), v(-0.075, axis + 0.045, 0.3), 0.004, BLUED));
    mesh.append(&rod(v(-0.055, axis + 0.065, 0.0), 0.05, 0.3, 0.018, 0.022, 14, BLUED));
    if loaded {
        // the PG-7's warhead: a 85 mm bulb on a neck, with a conical nose and a piezo fuze at the tip
        mesh.append(&rod(v(0.0, axis, 0.0), muzzle, muzzle + 0.04, 0.0235, 0.0235, 16, OLIVE));
        mesh.append(&rod(v(0.0, axis, 0.0), muzzle + 0.04, muzzle + 0.14, 0.0425, 0.0425, 22, OLIVE));
        mesh.append(&rod(v(0.0, axis, 0.0), muzzle + 0.14, muzzle + 0.27, 0.0425, 0.008, 22, OLIVE));
        mesh.append(&rod(v(0.0, axis, 0.0), muzzle + 0.27, muzzle + 0.31, 0.008, 0.008, 10, STEEL));
    }
    (mesh, v(-0.075, -0.13, -0.45), v(0.075, 0.115, muzzle))
}

pub(crate) fn grenade_mesh() -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    // an M67: a steel body 6.3 cm across, painted olive, a fuze on top, and the lever held down over it by a pin with a ring
    let mut mesh = MeshData::sphere(0.0315, 20, 14, OLIVE);
    mesh.append(&tube(v(0.0, 0.028, 0.0), v(0.0, 0.05, 0.0), 0.0135, 0.0125, 14, STEEL));
    mesh.append(&rounded_box(v(0.0095, -0.02, -0.0095), v(0.0125, 0.058, 0.0095), 0.002, STEEL));
    mesh.append(&rounded_box(v(-0.011, 0.054, -0.007), v(0.0125, 0.059, 0.007), 0.002, STEEL));
    mesh.append(&tube(v(-0.014, 0.05, 0.0), v(0.014, 0.05, 0.0), 0.0016, 0.0016, 6, STEEL));
    for k in 0..10 {
        let a = k as f32 * std::f32::consts::TAU / 10.0;
        mesh.append(&tube(v(-0.017, 0.05 + a.sin() * 0.011, a.cos() * 0.011), v(-0.017, 0.05 + (a + 0.63).sin() * 0.011, (a + 0.63).cos() * 0.011), 0.0012, 0.0012, 4, STEEL));
    }
    (mesh, v(-0.034, -0.034, -0.034), v(0.034, 0.06, 0.034))
}

pub(crate) fn charge_mesh() -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    // an M112 block of composition C-4: 28 by 5 by 3.8 cm in its clear wrapper, with a cap and a lead and the small remote
    let mut mesh = rounded_box(v(-0.025, -0.019, -0.14), v(0.025, 0.019, 0.14), 0.005, PUTTY);
    mesh.append(&rod(v(0.0, 0.0, 0.0), 0.14, 0.17, 0.004, 0.004, 8, BRASS));
    mesh.append(&rounded_box(v(-0.012, 0.019, -0.03), v(0.012, 0.034, 0.03), 0.003, POLYMER));
    mesh.append(&rod(v(0.0, 0.026, 0.0), 0.03, 0.14, 0.0012, 0.0012, 4, CARBON));
    (mesh, v(-0.025, -0.019, -0.14), v(0.025, 0.034, 0.17))
}

/// What a C-4 block of this size is worth in TNT, kg: 0.57 kg of composition C-4, whose relative effectiveness is 1.34.
pub const CHARGE_TNT: f32 = 0.76;
/// A hand grenade (an M67's 180 g of Composition B, which is 1.35 times TNT) and the steel round it.
const GRENADE_TNT: f32 = 0.24;
const GRENADE_CASING: f32 = 0.2;
const FUSE: f32 = 4.0;
/// The launch of the rocket, m/s, and what its motor brings it to and how fast it gets there. An RPG-7 round leaves the tube
/// at 115 m/s, and the sustainer takes it to 300 m/s in 0.5 s or so over 10 m.
const LEAVES_AT: f32 = 115.0;
const TOP_SPEED: f32 = 300.0;
const ACCELERATION: f32 = 370.0;
/// A rocket that has found nothing in this long goes off by itself, s (the PG-7's self-destruct is at 4.5 to 6 s).
const SELF_DESTRUCT: f32 = 5.0;
/// What it carries and what its casing is: a PG-7's 2.2 kg warhead holds about 0.8 kg of TNT's worth, in a kilogram of steel
/// (an estimate, the same as the sandbox's rocket).
const ROCKET_TNT: f32 = 0.8;
const ROCKET_STEEL: f32 = 1.0;
/// The gas that goes out of the back of the tube, kg·m/s: the rocket's momentum, 2.2 kg at 115 m/s, over the cone it goes out in.
const BACKBLAST: f32 = 250.0;
const BACKBLAST_REACH: f32 = 9.0;
/// How long a reload takes, s.
const RELOAD: f32 = 6.0;
/// The most charges one carries.
pub const MOST_CHARGES: usize = 4;
const STICKS_WITH: f32 = 300.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Rocket {
    position: Vec3,
    velocity: Vec3,
    age: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Grenade {
    object: ObjectId,
    /// The pin's out and the lever's held, so letting go throws it.
    pin_out: bool,
    fuse: Option<f32>,
}

#[derive(Default)]
pub(crate) struct Heavy {
    pub(crate) rockets: Vec<Rocket>,
    pub(crate) grenades: Vec<Grenade>,
    /// When each launcher will be loaded again, s on the context's clock; infinity if it's empty and not being loaded.
    pub(crate) loaded: Vec<(ObjectId, f32)>,
    /// How many charges each remote has put out, and the charges that are out.
    pub(crate) placed: Vec<(ObjectId, usize)>,
    pub(crate) charges: Vec<ObjectId>,
    /// What's to be thrown, as the player's `work_tool` takes it.
    pub(crate) throw: Option<(Item, f32)>,
}

fn loaded_at(ctx: &Context, item: Item) -> f32 {
    ctx.tools.heavy.loaded.iter().find(|l| l.0 == item.object).map_or(0.0, |l| l.1)
}

/// What the HUD says of the launcher or the remote in hand.
pub(crate) fn status(ctx: &Context, item: Item) -> String {
    use crate::tools::ToolKind;
    match crate::tools::gadget_of(Some(item)) {
        Some(ToolKind::Launcher) => match loaded_at(ctx, item) {
            t if t <= ctx.time => "LMB fire, backblast behind you".into(),
            t if t.is_finite() => "reloading".into(),
            _ => "empty: R to reload".into(),
        },
        Some(ToolKind::Grenade) => match ctx.tools.heavy.grenades.iter().find(|g| g.object == item.object) {
            Some(g) if g.pin_out => "pin out: let go of LMB to throw, flick the mouse for distance".into(),
            _ => "LMB pull the pin, release to throw (4 s fuse)".into(),
        },
        Some(ToolKind::Charge) => {
            let put = ctx.tools.heavy.placed.iter().find(|p| p.0 == item.object).map_or(0, |p| p.1);
            format!("LMB stick a charge ({} left), RMB detonate the {} out", MOST_CHARGES - put.min(MOST_CHARGES), ctx.tools.heavy.charges.len())
        }
        _ => String::new(),
    }
}

/// What the mouse does with one of these in hand, once a frame.
pub(crate) fn work(ctx: &mut Context, kind: crate::tools::ToolKind, item: Item, mine: &[ObjectId], input: crate::tools::ToolInput) {
    use crate::tools::ToolKind;
    let Some((position, rotation)) = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| (b.to_world(item.tip), b.rotation)) else { return };
    match kind {
        ToolKind::Launcher => launcher(ctx, item, mine, position, rotation, input),
        ToolKind::Grenade => grenade(ctx, item, input),
        ToolKind::Charge => charge(ctx, item, mine, input),
        _ => {}
    }
}

fn launcher(ctx: &mut Context, item: Item, mine: &[ObjectId], muzzle: Vec3, rotation: Quat, input: crate::tools::ToolInput) {
    let ready = loaded_at(ctx, item);
    let set = |ctx: &mut Context, when: f32| match ctx.tools.heavy.loaded.iter_mut().find(|l| l.0 == item.object) {
        Some(l) => l.1 = when,
        None => ctx.tools.heavy.loaded.push((item.object, when)),
    };
    if input.reload_pressed && !ready.is_finite() {
        set(ctx, ctx.time + RELOAD);
        show(ctx, item, ctx.time + RELOAD <= ctx.time);
    }
    if ready <= ctx.time && ready != 0.0 {
        // it comes up to full as soon as it's loaded, and the rocket's in the tube again
        ctx.tools.heavy.loaded.retain(|l| l.0 != item.object);
        show(ctx, item, true);
    }
    if !input.primary_pressed || ready > ctx.time {
        return;
    }
    let forward = rotation * Vec3::Z;
    set(ctx, f32::INFINITY);
    show(ctx, item, false);
    ctx.tools.heavy.rockets.push(Rocket { position: muzzle + forward * 0.3, velocity: forward * LEAVES_AT, age: 0.0 });
    // the backblast goes out of the back of the tube in a cone and shoves what's in it, and the tube kicks a little
    let mut rng = Rng::new(ctx.next_seed());
    let back = -forward;
    let rays = 24;
    for _ in 0..rays {
        let way = rng.cone(back, 0.3);
        if let Some(hit) = ctx.world.raycast_filtered(muzzle - forward * 0.3, way, BACKBLAST_REACH, |b, _| ctx.object_of(b).is_some_and(|id| !mine.contains(&id))) {
            let nearness = 1.0 - hit.distance / BACKBLAST_REACH;
            let push = way * BACKBLAST / rays as f32 * nearness * nearness;
            ctx.world.apply_impulse(hit.body, push, hit.point);
        }
    }
    ctx.tools.puffs.throw(&mut rng, Stuff::Flame, muzzle - forward * 0.35, back, (0.3, 14.0), 26);
    ctx.tools.puffs.throw(&mut rng, Stuff::Smoke, muzzle - forward * 0.35, back, (0.5, 8.0), 14);
    ctx.tools.puffs.throw(&mut rng, Stuff::Smoke, muzzle, forward, (0.3, 4.0), 8);
    if let Some(b) = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|h| ctx.world.body_mut(h)) {
        b.apply_impulse(back * 40.0, muzzle);
    }
}

/// Draws the launcher with its rocket in it or without.
fn show(ctx: &mut Context, item: Item, loaded: bool) {
    let Some(crate::ItemKind::Gun(gun)) = Some(item.kind) else { return };
    let (mesh, low, high) = launcher_mesh(gun.grip_to_muzzle, loaded);
    ctx.set_look(item.object, &shifted(mesh, -(low + high) * 0.5));
}

fn grenade(ctx: &mut Context, item: Item, input: crate::tools::ToolInput) {
    let at = ctx.tools.heavy.grenades.iter().position(|g| g.object == item.object);
    let at = at.unwrap_or_else(|| {
        ctx.tools.heavy.grenades.push(Grenade { object: item.object, pin_out: false, fuse: None });
        ctx.tools.heavy.grenades.len() - 1
    });
    if input.primary_pressed && !ctx.tools.heavy.grenades[at].pin_out {
        ctx.tools.heavy.grenades[at].pin_out = true;
    }
    // letting go of the lever throws it, and the fuse starts when it flies off: as fast as the flick, and further up than level
    if ctx.tools.heavy.grenades[at].pin_out && !input.primary && ctx.tools.heavy.grenades[at].fuse.is_none() {
        ctx.tools.heavy.grenades[at].fuse = Some(FUSE);
        let speed = (6.0 + 2.5 * input.flick).clamp(6.0, 26.0);
        ctx.tools.heavy.throw = Some((item, speed));
    }
}

fn charge(ctx: &mut Context, item: Item, mine: &[ObjectId], input: crate::tools::ToolInput) {
    let (eye, look) = (ctx.camera.position, ctx.camera.forward());
    if input.secondary_pressed {
        for id in std::mem::take(&mut ctx.tools.heavy.charges) {
            if let Some(at) = ctx.objects.get(id).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| b.position) {
                ctx.queue_explosion(at, CHARGE_TNT);
                ctx.despawn(id);
            }
        }
        return;
    }
    let remote = item.object;
    let put = ctx.tools.heavy.placed.iter().find(|p| p.0 == remote).map_or(0, |p| p.1);
    if !input.primary_pressed || put >= MOST_CHARGES {
        return;
    }
    // stuck to whatever's within an arm's reach where they look
    let Some(hit) = ctx.world.raycast_filtered(eye, look, 2.6, |b, _| ctx.object_of(b).is_some_and(|id| !mine.contains(&id))) else { return };
    let (mesh, low, high) = charge_mesh();
    let turn = Quat::from_rotation_arc(Vec3::Y, hit.normal);
    let body = Body::new_dynamic(Shape::cuboid(Vec3::new(0.025, 0.019, 0.14)), 0.57 / (0.05 * 0.038 * 0.28)).with_position(hit.point + hit.normal * 0.019).with_rotation(turn).with_friction(0.8);
    let id = ctx.spawn_with_mesh(body, shifted(mesh, -(low + high) * 0.5), PUTTY);
    if let Some(handle) = ctx.objects.get(id).and_then(|o| o.body) {
        ctx.world.add_joint(handle, hit.body, JointDesc::weld(hit.point).breakable(STICKS_WITH));
    }
    ctx.tools.heavy.charges.push(id);
    match ctx.tools.heavy.placed.iter_mut().find(|p| p.0 == remote) {
        Some(p) => p.1 += 1,
        None => ctx.tools.heavy.placed.push((remote, 1)),
    }
}

/// A frame of everything that flies or burns: the rockets, and the grenades' fuses.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    rockets(ctx, dt);
    grenades(ctx, dt);
}

fn rockets(ctx: &mut Context, dt: f32) {
    if ctx.tools.heavy.rockets.is_empty() {
        return;
    }
    let mut rng = Rng::new(ctx.next_seed());
    let list = std::mem::take(&mut ctx.tools.heavy.rockets);
    for mut r in list {
        r.age += dt;
        let speed = (r.velocity.length() + ACCELERATION * dt).min(TOP_SPEED);
        let way = r.velocity.normalize_or(Vec3::Z);
        r.velocity = way * speed;
        let step = r.velocity * dt;
        let hit = ctx.world.raycast(r.position, way, step.length() + 0.1);
        let blow = hit.map(|h| h.point + h.normal * 0.2).or((r.age >= SELF_DESTRUCT).then_some(r.position));
        if let Some(at) = blow {
            ctx.queue_explosion(at, ROCKET_TNT);
            ctx.burst_casing(at, ROCKET_TNT, ROCKET_STEEL);
            continue;
        }
        r.position += step;
        // the motor's flame and the trail of smoke it leaves
        ctx.tools.puffs.throw(&mut rng, Stuff::Flame, r.position - way * 0.35, -way, (0.1, 6.0), 2);
        ctx.tools.puffs.throw(&mut rng, Stuff::Smoke, r.position - way * 0.4, -way, (0.15, 1.0), 1);
        ctx.extra_lights.push(PointLight { position: r.position - way * 0.5, radius: 6.0, color: Vec3::new(1.0, 0.6, 0.2), intensity: 2.0 });
        ctx.tools.heavy.rockets.push(r);
    }
}

fn grenades(ctx: &mut Context, dt: f32) {
    let list = std::mem::take(&mut ctx.tools.heavy.grenades);
    for mut g in list {
        let Some(item) = ctx.items.iter().copied().find(|i| i.object == g.object) else { continue };
        let Some(at) = ctx.objects.get(g.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| b.position) else { continue };
        // dropped with the lever still held down: it flies off, and the fuse begins
        if g.pin_out && g.fuse.is_none() && item.holder(ctx).is_none() {
            g.fuse = Some(FUSE);
        }
        if let Some(left) = g.fuse.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                ctx.queue_explosion(at, GRENADE_TNT);
                ctx.burst_casing(at, GRENADE_TNT, GRENADE_CASING);
                ctx.items.retain(|i| i.object != g.object);
                ctx.despawn(g.object);
                continue;
            }
        }
        ctx.tools.heavy.grenades.push(g);
    }
}

/// What the rockets in the air look like: the warhead, drawn as a few dots along its length.
pub(crate) fn particles(ctx: &Context, out: &mut Vec<Particle>) {
    for r in &ctx.tools.heavy.rockets {
        let way = r.velocity.normalize_or(Vec3::Z);
        for k in 0..7 {
            let radius = if k < 3 { 0.045 } else { 0.022 };
            out.push(Particle { position: r.position - way * 0.06 * k as f32 + way * 0.1, radius, velocity: Vec3::ZERO, softness: 0.0, color: Vec4::new(0.16, 0.2, 0.09, 1.0) });
        }
    }
}

/// A bolt that has stopped in something (or in someone) stays there: a shaft is left sticking out and welded to what it's in.
pub(crate) fn stick_bolt(ctx: &mut Context, round: &Round, into: BodyHandle, tip: Vec3, dir: Vec3) {
    if !round.pins || round.caliber < 0.006 {
        return;
    }
    let long = 0.4;
    let half = Vec3::new(0.004, 0.004, long * 0.5);
    let mut mesh = rod(Vec3::ZERO, -long * 0.5, long * 0.5 - 0.04, 0.0043, 0.0043, 8, CARBON);
    mesh.append(&rod(Vec3::ZERO, long * 0.5 - 0.04, long * 0.5, 0.0043, 0.0006, 8, STEEL));
    for k in 0..3 {
        let turn = Quat::from_rotation_z(k as f32 * std::f32::consts::TAU / 3.0);
        let vane = [Vec3::new(-0.0005, 0.004, -long * 0.5), Vec3::new(0.0005, 0.004, -long * 0.5), Vec3::new(-0.0005, 0.016, -long * 0.5 + 0.005), Vec3::new(0.0005, 0.016, -long * 0.5 + 0.005), Vec3::new(-0.0005, 0.004, -long * 0.5 + 0.06), Vec3::new(0.0005, 0.004, -long * 0.5 + 0.06)].map(|p| turn * p);
        if let Some(hull) = Hull::from_points(&vane) {
            mesh.append(&hull_mesh(&hull, FLETCH, FLETCH));
        }
    }
    let turn = Quat::from_rotation_arc(Vec3::Z, dir);
    let mass = round.mass;
    let body = Body::new_dynamic(Shape::cuboid(half), mass / (half.x * half.y * half.z * 8.0)).with_position(tip - dir * long * 0.5).with_rotation(turn);
    // it's partly inside what it hit, so the two mustn't push each other apart: both in the same group, which a hit body keeps
    let group = ctx.world.body(into).map_or(0, |b| b.collision_group);
    let group = if group != 0 { group } else { 0xB000 + ctx.next_seed() as u32 % 0x400 };
    let id = ctx.spawn_with_mesh(body, mesh, CARBON);
    let Some(prop) = ctx.objects.get(id).and_then(|o| o.body) else { return };
    for handle in [prop, into] {
        if let Some(b) = ctx.world.body_mut(handle) {
            b.collision_group = group;
        }
    }
    ctx.world.add_joint(prop, into, JointDesc::weld(tip).breakable(1500.0));
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::ballistics::{BUCKSHOT, BUCKSHOT_SAWN, GUNS, R44MAG, R45ACP};
    use crate::items::spawn_item;
    use crate::tools::{ToolInput, ToolKind, GADGETS};
    use crate::ItemKind;
    use glengine_physics::Shape;

    fn run(ctx: &mut Context, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            ctx.time += 1.0 / 60.0;
            ctx.step_physics(1.0 / 60.0);
            while ctx.work_on_explosions() {}
        }
    }

    fn gadget(name: &str) -> &'static Gun {
        GADGETS.iter().find(|g| g.name == name).unwrap()
    }

    #[test]
    fn a_grenade_goes_off_four_seconds_after_its_lever_is_let_go_and_the_casing_wounds_who_is_near() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let person = crate::human::spawn_human(ctx, Vec3::new(0.0, 0.0, -3.0), 0.0, 1.75, 75.0);
            let item = spawn_item(ctx, ItemKind::Gun(gadget("hand grenade")), Vec3::new(0.0, 0.05, -2.0), Quat::IDENTITY);
            run(ctx, 0.5);
            ctx.tools.heavy.grenades.push(Grenade { object: item.object, pin_out: true, fuse: Some(FUSE) });
            // dropped a meter from them
            run(ctx, 3.8);
            assert!(ctx.humans[person].injuries.is_empty() && ctx.items.iter().any(|i| i.object == item.object), "it went off early");
            run(ctx, 0.5);
            let shot = ctx.humans[person].injuries.iter().filter(|i| i.harm == crate::injury::Harm::Shot).count();
            assert!(!ctx.items.iter().any(|i| i.object == item.object) && shot > 0, "{shot} fragment wounds, the grenade still there: {}", ctx.items.iter().any(|i| i.object == item.object));
        });
    }

    #[test]
    fn a_rocket_covers_100_m_in_about_half_a_second_and_goes_off_on_the_wall_it_meets() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.world.gravity = Vec3::ZERO;
            let wall = Body::new_static(Shape::cuboid(Vec3::new(2.0, 2.0, 0.3))).with_position(Vec3::new(0.0, 1.5, -100.0)).with_density(2400.0);
            ctx.spawn_destructible(wall, Material::CONCRETE, crate::context::Destructible::concrete());
            let before = ctx.world.bodies().count();
            ctx.tools.heavy.rockets.push(Rocket { position: Vec3::new(0.0, 1.5, 0.0), velocity: -Vec3::Z * LEAVES_AT, age: 0.0 });
            let mut flew = 0.0;
            while !ctx.tools.heavy.rockets.is_empty() && flew < 2.0 {
                run(ctx, 1.0 / 60.0);
                flew += 1.0 / 60.0;
            }
            run(ctx, 0.5);
            assert!((0.4..0.8).contains(&flew), "it took {flew:.2} s");
            assert!(ctx.world.bodies().count() > before + 5, "the wall is {} bodies, from {before}", ctx.world.bodies().count());
        });
    }

    #[test]
    fn a_charge_stuck_to_a_crate_goes_off_when_the_remote_is_pressed_and_not_before() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.world.gravity = Vec3::ZERO;
            let body = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.3)), 400.0).with_position(Vec3::new(0.0, 1.5, -2.0)), Material::WOOD);
            let crate_body = ctx.objects.get(body).and_then(|o| o.body).unwrap();
            ctx.camera.position = Vec3::new(0.0, 1.5, 0.0);
            ctx.camera.yaw = 0.0;
            ctx.camera.pitch = 0.0;
            let remote = spawn_item(ctx, ItemKind::Gun(gadget("plastic explosive")), Vec3::new(1.0, 1.0, 0.0), Quat::IDENTITY);
            let joints = ctx.world.joints().count();
            work(ctx, ToolKind::Charge, remote, &[], ToolInput { primary_pressed: true, ..Default::default() });
            assert_eq!(ctx.world.joints().count(), joints + 1, "nothing was stuck on");
            run(ctx, 1.0);
            assert!(ctx.world.body(crate_body).unwrap().linear_velocity.length() < 0.5, "it went off by itself");
            work(ctx, ToolKind::Charge, remote, &[], ToolInput { secondary_pressed: true, ..Default::default() });
            run(ctx, 0.3);
            let speed = ctx.world.body(crate_body).map_or(f32::MAX, |b| b.linear_velocity.length());
            assert!(speed > 10.0 && ctx.tools.heavy.charges.is_empty(), "the crate went at {speed:.1} m/s");
        });
    }

    #[test]
    fn a_44_carries_about_three_times_the_energy_of_a_45_and_a_sawn_off_spreads_its_shot_twice_as_wide() {
        let energy = |r: &Round| 0.5 * r.mass * r.speed * r.speed;
        assert!(energy(&R44MAG) > 2.5 * energy(&R45ACP), "{} J against {} J", energy(&R44MAG), energy(&R45ACP));
        // nine pellets at a wall 10 m off: how far from the middle of them the furthest is
        let pattern = |round: &'static Round| {
            let mut radius = 0.0;
            crate::context::tests::with_test_context(|ctx| {
                ctx.world.gravity = Vec3::ZERO;
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(5.0, 5.0, 0.2))).with_position(Vec3::new(0.0, 0.0, -10.2)), Material::CONCRETE);
                let first = ctx.fire(round, Vec3::ZERO, -Vec3::Z, 1.0);
                run(ctx, 0.5);
                let at: Vec<Vec3> = (first..first + round.pellets).filter_map(|k| ctx.shots.get(k)?.legs.first().map(|l| l.entry)).collect();
                assert!(at.len() >= 7, "{} of the pellets hit", at.len());
                let middle = at.iter().sum::<Vec3>() / at.len() as f32;
                radius = at.iter().map(|p| p.distance(middle)).fold(0.0, f32::max);
            });
            radius
        };
        let (choked, sawn) = (pattern(&BUCKSHOT), pattern(&BUCKSHOT_SAWN));
        assert!(sawn > 1.5 * choked, "{sawn:.2} m against {choked:.2} m");
    }

    #[test]
    fn a_crossbow_bolt_through_a_plank_into_the_wall_pins_it_and_stays_in() {
        crate::context::tests::with_test_context(|ctx| {
            let timber = Material::new(Vec3::new(0.6, 0.45, 0.25), 0.7, 0.0, Surface::Wood);
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(1.0, 1.5, 0.05))).with_position(Vec3::new(0.0, 1.5, -5.0)), timber);
            let id = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::new(0.15, 0.15, 0.01)), 600.0).with_position(Vec3::new(0.0, 1.5, -4.94)), timber);
            let plank = ctx.objects.get(id).unwrap().body.unwrap();
            let crossbow = GUNS.iter().find(|g| g.name == "crossbow").unwrap();
            let (bodies, joints) = (ctx.world.bodies().count(), ctx.world.joints().count());
            ctx.pull_trigger(crossbow, Vec3::new(0.0, 1.5, -1.0), -Vec3::Z, Vec3::ZERO);
            run(ctx, 1.0);
            assert_eq!(ctx.world.joints().count(), joints + 2, "the bolt pinned nothing or stayed loose");
            assert_eq!(ctx.world.bodies().count(), bodies + 1, "no bolt is left in it");
            assert!(ctx.world.body(plank).unwrap().position.y > 1.3, "the plank came down");
        });
    }
}
