//! What can be worked by hand in a house: doors on their hinges, light switches, what's plugged in, and
//! the breakers.

use crate::context::{Context, ObjectId};
use crate::meshing::{rounded_box, tube};
use crate::structures::freeze;
use glam::{Quat, Vec3};
use glengine_physics::{Body, JointDesc, JointHandle, Shape};
use glengine_render::{Material, MeshData, Surface};

const BRASS: Material = Material::new(Vec3::new(0.7, 0.52, 0.22), 0.28, 1.0, Surface::Plain);
const SWITCH: Material = Material::new(Vec3::new(0.88, 0.88, 0.86), 0.35, 0.0, Surface::Plain);
const DOOR: Vec3 = Vec3::new(0.762, 1.981, 0.04);

/// How far the solid part of a door stops short of its edges. Turning about the middle of its thickness, a
/// square corner right on the hinge would sweep into the wall, and anything the world takes to be in touch,
/// within 4 cm, is woken by it swinging past.
const EASED: Vec3 = Vec3::new(0.085, 0.036, 0.0);

/// A door hung in a house.
pub struct HungDoor {
    pub object: ObjectId,
    hinge: JointHandle,
    /// Where its handle is, in its own space.
    knob: Vec3,
    /// Which way it opens, rad.
    out: f32,
    pub open: bool,
}

/// A switch on a wall, and the light it works, by circuit and appliance of a house's `Electrics`.
pub struct Switch {
    pub object: ObjectId,
    house: usize,
    circuit: usize,
    appliance: usize,
}

/// Something in reach that can be worked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fixture {
    Door(usize),
    Switch(usize),
    /// House, circuit, appliance.
    Appliance(usize, usize, usize),
    /// A house's consumer unit.
    Breakers(usize),
}

/// A four-panel pine door `half` big each way, its middle at the origin and its hinges towards -X.
fn door_mesh(half: Vec3, wood: Material) -> MeshData {
    let v = Vec3::new;
    let mut mesh = MeshData::default();
    let mut bar = |x0: f32, x1: f32, y0: f32, y1: f32, z: f32| mesh.append(&rounded_box(v(x0, y0, -z), v(x1, y1, z), 0.004, wood));
    // stiles up the sides and the middle, rails across, and thin panels set into what's left
    let stile = 0.1;
    bar(-half.x, -half.x + stile, -half.y, half.y, half.z);
    bar(half.x - stile, half.x, -half.y, half.y, half.z);
    bar(-0.05, 0.05, -half.y + 0.2, half.y - 0.1, half.z);
    for (y0, y1) in [(-half.y, -half.y + 0.2), (-0.16, 0.04), (half.y - 0.1, half.y)] {
        bar(-half.x + stile, half.x - stile, y0, y1, half.z);
    }
    for (x0, x1) in [(-half.x + stile, -0.05), (0.05, half.x - stile)] {
        for (y0, y1) in [(-half.y + 0.2, -0.16), (0.04, half.y - 0.1)] {
            bar(x0, x1, y0, y1, half.z * 0.35);
            bar(x0 + 0.035, x1 - 0.035, y0 + 0.035, y1 - 0.035, half.z * 0.65);
        }
    }
    for side in [1.0f32, -1.0] {
        let at = v(half.x - 0.055, -0.06, half.z * side);
        mesh.append(&rounded_box((at - v(0.022, 0.07, 0.003)).min(at + v(0.022, 0.07, 0.003)), at + v(0.022, 0.07, 0.003), 0.002, BRASS));
        mesh.append(&tube(at, at + Vec3::Z * 0.045 * side, 0.009, 0.009, 10, BRASS));
        mesh.append(&tube(at + Vec3::Z * 0.03 * side, at + Vec3::Z * 0.05 * side, 0.018, 0.027, 16, BRASS));
        mesh.append(&tube(at + Vec3::Z * 0.05 * side, at + Vec3::Z * 0.062 * side, 0.027, 0.014, 16, BRASS));
    }
    mesh
}

/// Hangs a door in a doorway `tall` m high: `at` is the bottom of its hinge side, `turn` takes +X across the opening,
/// and it's screwed to `post`.
pub(crate) fn hang_door(ctx: &mut Context, at: Vec3, turn: Quat, tall: f32, out: f32, post: ObjectId, wood: Material) {
    let half = DOOR.with_y(DOOR.y.min(tall - 0.018)) * 0.5;
    // a centimeter off the floor and a few millimeters round the edges
    let middle = at + turn * Vec3::new(half.x + 0.004, half.y + 0.01, 0.0);
    let body = Body::new_dynamic(Shape::cuboid(half - EASED), 420.0).with_position(middle).with_rotation(turn).with_friction(0.4);
    let planks = crate::context::Destructible { inner: wood, toughness: 90.0, ..crate::context::Destructible::wood() };
    let object = ctx.spawn_destructible(body, wood, planks);
    ctx.set_look(object, &door_mesh(half, wood));
    let handle = |id: ObjectId| ctx.objects.get(id).and_then(|o| o.body);
    let (Some(door), Some(frame)) = (handle(object), handle(post)) else { return };
    let hinge = JointDesc::hinge(at + Vec3::Y * half.y, Vec3::Y).limits(out.min(0.0), out.max(0.0)).damping(1.5).breakable(6000.0).quiet();
    if let Some(hinge) = ctx.world.add_joint(frame, door, hinge) {
        ctx.doors.push(HungDoor { object, hinge, knob: Vec3::new(half.x - 0.06, -0.06, 0.0), out, open: false });
        freeze(ctx, &[object]);
    }
}

/// Puts a cottage's own front door, already hung on `hinge`, among those that can be worked, and draws it as
/// the ledged oak one it is: upright boards on cross timbers, with iron straps and a ring.
pub(crate) fn front_door_mesh(half: Vec3, oak: Material) -> MeshData {
    const IRON: Material = Material::new(Vec3::new(0.05, 0.05, 0.055), 0.6, 0.8, Surface::Metal);
    let v = Vec3::new;
    let mut mesh = MeshData::default();
    let boards = 6;
    for k in 0..boards {
        let x = |k: usize| -half.x + 2.0 * half.x * k as f32 / boards as f32;
        // no two boards quite the same color
        let wood = Material { color: oak.color * (0.88 + 0.06 * ((k * 5) % 4) as f32), ..oak };
        mesh.append(&rounded_box(v(x(k) + 0.001, -half.y, -half.z), v(x(k + 1) - 0.001, half.y, half.z * 0.5), 0.004, wood));
    }
    for y in [-0.72, 0.0, 0.72] {
        mesh.append(&rounded_box(v(-half.x + 0.04, y - 0.07, half.z * 0.5), v(half.x - 0.04, y + 0.07, half.z), 0.005, oak));
    }
    for y in [-0.7, 0.7] {
        mesh.append(&rounded_box(v(-half.x, y - 0.022, -half.z - 0.005), v(half.x * 0.6, y + 0.022, -half.z), 0.002, IRON));
        for k in 0..5 {
            let x = -half.x + 0.06 + k as f32 * half.x * 0.36;
            mesh.append(&tube(v(x, y, -half.z - 0.002), v(x, y, -half.z - 0.011), 0.009, 0.004, 8, IRON));
        }
    }
    let knob = v(half.x - 0.09, -0.05, 0.0);
    for side in [1.0f32, -1.0] {
        let at = knob + Vec3::Z * half.z * side;
        let ring = |i: usize| at + v((i as f32 * 0.449).sin() * 0.035, (i as f32 * 0.449).cos() * 0.035 - 0.03, 0.016 * side);
        for i in 0..14 {
            mesh.append(&tube(ring(i), ring(i + 1), 0.005, 0.005, 6, IRON));
        }
        mesh.append(&tube(at, at + Vec3::Z * 0.02 * side, 0.014, 0.01, 10, IRON));
    }
    mesh
}

pub(crate) fn front_door(ctx: &mut Context, object: ObjectId, half: Vec3, hinge: JointHandle, oak: Material) {
    let mesh = front_door_mesh(half, oak);
    ctx.set_look(object, &mesh);
    if let Some(body) = ctx.objects.get(object).and_then(|o| o.body).and_then(|b| ctx.world.body_mut(b)) {
        body.shape = Shape::cuboid(half - EASED);
    }
    let knob = Vec3::new(half.x - 0.09, -0.05, 0.0);
    ctx.doors.push(HungDoor { object, hinge, knob, out: -1.5, open: false });
}

pub(crate) fn fit_switch(ctx: &mut Context, at: Vec3, turn: Quat, house: usize, circuit: usize, appliance: usize) {
    let plate = Body::new_static(Shape::cuboid(Vec3::new(0.043, 0.043, 0.005))).with_position(at).with_rotation(turn);
    let mut mesh = rounded_box(Vec3::new(-0.043, -0.043, -0.005), Vec3::new(0.043, 0.043, 0.005), 0.003, SWITCH);
    mesh.append(&rounded_box(Vec3::new(-0.006, -0.011, 0.002), Vec3::new(0.006, 0.011, 0.009), 0.002, SWITCH));
    let object = ctx.spawn_with_mesh(plate, mesh, SWITCH);
    ctx.switches.push(Switch { object, house, circuit, appliance });
}

/// What's in reach of someone at `eye` looking along `look`.
pub fn fixture_near(ctx: &Context, eye: Vec3, look: Vec3) -> Option<Fixture> {
    const REACH: f32 = 1.5;
    let place = |id: ObjectId, local: Vec3| Some(ctx.world.body(ctx.objects.get(id)?.body?)?.to_world(local));
    let doors = ctx.doors.iter().enumerate().map(|(i, d)| (Fixture::Door(i), place(d.object, d.knob), 0.45));
    let switches = ctx.switches.iter().enumerate().map(|(i, s)| (Fixture::Switch(i), place(s.object, Vec3::ZERO), 0.16));
    let houses = ctx.electrics.iter().enumerate();
    let breakers = houses.clone().map(|(h, e)| (Fixture::Breakers(h), place(e.unit(), Vec3::ZERO), 0.25));
    let plugged = houses.flat_map(|(h, e)| {
        e.circuits.iter().enumerate().flat_map(move |(c, circuit)| circuit.appliances.iter().enumerate().filter(|(_, a)| !a.name.ends_with("light")).map(move |(a, appliance)| (Fixture::Appliance(h, c, a), appliance.object())))
    });
    let plugged = plugged.map(|(what, id)| (what, place(id, Vec3::ZERO), 0.4));
    doors
        .chain(switches)
        .chain(breakers)
        .chain(plugged)
        .filter_map(|(what, at, wide)| {
            let to = at? - eye;
            let aside = to.reject_from(look).length() / wide;
            (to.length() < REACH && to.dot(look) > 0.0 && aside < 1.0).then_some((what, aside * wide))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|f| f.0)
}

impl Fixture {
    /// What working it would do.
    pub fn says(self, ctx: &Context) -> String {
        match self {
            Fixture::Door(i) => if ctx.doors[i].open { "shut the door" } else { "open the door" }.into(),
            Fixture::Switch(i) => {
                let s = &ctx.switches[i];
                format!("switch the {}", ctx.electrics[s.house].circuits[s.circuit].appliances[s.appliance].name)
            }
            Fixture::Appliance(h, c, a) => {
                let appliance = &ctx.electrics[h].circuits[c].appliances[a];
                format!("switch the {} {}", appliance.name, if appliance.on { "off" } else { "on" })
            }
            Fixture::Breakers(h) => match ctx.electrics[h].circuits.iter().filter(|c| !c.on).map(|c| c.name).collect::<Vec<_>>() {
                off if off.is_empty() => "breakers: all on. Switch the lot off".into(),
                off => format!("reset the breakers: {} off", off.join(", ")),
            },
        }
    }

    pub fn work(self, ctx: &mut Context) {
        match self {
            Fixture::Door(i) => {
                let door = &mut ctx.doors[i];
                door.open ^= true;
                // a hand's push, enough to swing it and no more
                let (hinge, to) = (door.hinge, if door.open { door.out } else { 0.0 });
                ctx.world.drive(hinge, Quat::from_rotation_y(to), [14.0; 2]);
            }
            Fixture::Switch(i) => {
                let s = &ctx.switches[i];
                let light = &mut ctx.electrics[s.house].circuits[s.circuit].appliances[s.appliance];
                light.on ^= true;
            }
            Fixture::Appliance(h, c, a) => ctx.electrics[h].circuits[c].appliances[a].on ^= true,
            Fixture::Breakers(h) => {
                let circuits = &mut ctx.electrics[h].circuits;
                let up = circuits.iter().any(|c| !c.on);
                circuits.iter_mut().for_each(|c| c.on = up);
            }
        }
    }
}
