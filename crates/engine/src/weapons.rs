//! The hand weapons that come off a supermarket's shelves and out of its back rooms: knives, a cleaver, a machete, bats,
//! a rolling pin, a frying pan, a spade, a fork and a wine bottle, with their meshes. Their weights and sizes are
//! those of ordinary ones (a chef's knife is 20 cm of blade and 200 g, a baseball bat 86 cm and 0.9 kg, a 26 cm cast
//! iron pan 2.3 kg, a 750 ml bottle 30 cm and 1.25 kg full). Like the rest, in an item's own space they point along +Z
//! with +Y up and the right hand at the origin, and an edge faces -Y.

use crate::context::{Context, ObjectId};
use crate::tools::ToolKind;
use crate::ballistics::Action;
use crate::items::{remake_end, HandTool, Item, HAND_TOOLS};
use crate::puffs::Stuff;
use crate::ItemKind;
use crate::meshing::{hull_mesh, rounded_box, tube, DentMesh};
use glam::Vec3;
use glengine_physics::{Body, Hull, Rng, Shape};
use glengine_render::{Material, MeshData, Surface};


const STEEL: Material = Material::new(Vec3::new(0.66, 0.66, 0.68), 0.25, 1.0, Surface::Metal);
const DULL_STEEL: Material = Material::new(Vec3::new(0.5, 0.5, 0.52), 0.4, 1.0, Surface::Metal);
const IRON: Material = Material::new(Vec3::new(0.05, 0.05, 0.055), 0.55, 0.6, Surface::Metal);
const POLYMER: Material = Material::new(Vec3::new(0.035, 0.035, 0.04), 0.6, 0.0, Surface::Plain);
const ASH: Material = Material::new(Vec3::new(0.47, 0.35, 0.21), 0.6, 0.0, Surface::Wood);
const MAPLE: Material = Material::new(Vec3::new(0.78, 0.6, 0.38), 0.45, 0.0, Surface::Wood);
const WILLOW: Material = Material::new(Vec3::new(0.84, 0.7, 0.5), 0.5, 0.0, Surface::Wood);
const BEECH: Material = Material::new(Vec3::new(0.72, 0.52, 0.32), 0.55, 0.0, Surface::Wood);
const CANE: Material = Material::new(Vec3::new(0.5, 0.36, 0.2), 0.7, 0.0, Surface::Wood);
const TAPE: Material = Material::new(Vec3::new(0.02, 0.02, 0.025), 0.9, 0.0, Surface::Plain);
const GLASS: Material = Material::new(Vec3::new(0.05, 0.22, 0.09), 0.08, 0.0, Surface::Glass);
const LABEL: Material = Material::new(Vec3::new(0.86, 0.8, 0.62), 0.8, 0.0, Surface::Plain);
const RED: Material = Material::new(Vec3::new(0.75, 0.03, 0.02), 0.35, 0.0, Surface::Plain);
const WHITE_LABEL: Material = Material::new(Vec3::new(0.88, 0.88, 0.85), 0.6, 0.0, Surface::Plain);
const BRASS_GAUGE: Material = Material::new(Vec3::new(0.65, 0.5, 0.2), 0.3, 1.0, Surface::Metal);
const STEEL_PIN: Material = Material::new(Vec3::new(0.6, 0.6, 0.62), 0.3, 1.0, Surface::Metal);
const FOIL: Material = Material::new(Vec3::new(0.55, 0.1, 0.1), 0.35, 0.6, Surface::Plain);

/// What a broken wine bottle's neck is called in `HAND_TOOLS`.
pub const BROKEN_BOTTLE: &str = "broken bottle";

/// A blade given by its outline from the side as (height from the edge's line up, length along it, half thickness):
/// the thickness at the spine and a point at the edge. The edge faces -Y, so the spine is the high side.
fn blade(outline: &[(f32, f32, f32)], material: Material) -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    let points: Vec<Vec3> = outline.iter().flat_map(|&(y, z, t)| if t > 0.0 { vec![v(t, y, z), v(-t, y, z)] } else { vec![v(0.0, y, z)] }).collect();
    let mesh = Hull::from_points(&points).map_or_else(MeshData::default, |hull| DentMesh::new(&hull, material, material, 0.03).mesh);
    let (min, max) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    (mesh, min, max)
}

/// A solid of revolution about the Z axis from stations of (z, radius), a ring of cones end to end.
fn lathe(stations: &[(f32, f32)], sides: usize, material: Material) -> MeshData {
    let mut mesh = MeshData::default();
    for pair in stations.windows(2) {
        mesh.append(&tube(Vec3::new(0.0, 0.0, pair[0].0), Vec3::new(0.0, 0.0, pair[1].0), pair[0].1, pair[1].1, sides, material));
    }
    mesh
}

/// The handle's mesh, the end's, and the box the end fills, for the weapons here. None for the others.
pub(crate) fn meshes(tool: &HandTool) -> Option<(MeshData, MeshData, (Vec3, Vec3))> {
    let v = Vec3::new;
    let (butt, from, tip) = (-tool.butt, tool.end_from, tool.tip);
    let mut hilt = MeshData::default();
    let mut end = MeshData::default();
    let reach = match tool.name {
        "kitchen knife" | "bread knife" => {
            let serrated = tool.name == "bread knife";
            // a rounded handle riveted on, a bolster, and a blade with its spine straight and its edge curving up to the point
            hilt.append(&rounded_box(v(-0.011, -0.016, butt), v(0.011, 0.014, from - 0.008), 0.008, POLYMER));
            hilt.append(&rounded_box(v(-0.003, -0.018, from - 0.012), v(0.003, 0.02, from + 0.002), 0.001, STEEL));
            let h = if serrated { 0.014 } else { 0.021 };
            let n = tip - from;
            let (mesh, lo, hi) = blade(
                &[(-h, from, 0.0014), (h, from, 0.0014), (h, from + n * 0.8, 0.001), (h * 0.5, tip - 0.006, 0.0007), (-h * 0.2, tip, 0.0), (-h * 0.8, from + n * 0.5, 0.0), (-h, from + n * 0.1, 0.0)],
                STEEL,
            );
            end.append(&mesh);
            if serrated {
                // the teeth: every 4 mm along the edge, each a little wedge
                for k in 0..((n - 0.03) / 0.004) as usize {
                    let z = from + 0.01 + k as f32 * 0.004;
                    end.append(&rounded_box(v(-0.0008, -h - 0.0025, z), v(0.0008, -h + 0.001, z + 0.0025), 0.0003, DULL_STEEL));
                }
            }
            (v(lo.x, lo.y - if serrated { 0.0025 } else { 0.0 }, lo.z), hi)
        }
        "meat cleaver" => {
            // a rectangle of steel with a hole near the spine to hang it by, and a riveted wooden handle
            hilt.append(&rounded_box(v(-0.012, -0.02, butt), v(0.012, 0.014, from - 0.006), 0.006, ASH));
            for z in [butt + 0.025, butt + 0.065] {
                hilt.append(&tube(v(-0.0135, -0.003, z), v(0.0135, -0.003, z), 0.003, 0.003, 8, STEEL));
            }
            hilt.append(&rounded_box(v(-0.0025, -0.018, from - 0.01), v(0.0025, 0.062, from + 0.002), 0.001, STEEL));
            let h = 0.055;
            let (mesh, lo, hi) = blade(&[(-h, from, 0.0004), (h, from, 0.0022), (h, tip - 0.006, 0.0022), (h - 0.012, tip, 0.0015), (-h + 0.012, tip, 0.0003), (-h, tip - 0.01, 0.0002)], STEEL);
            end.append(&mesh);
            (lo, hi)
        }
        "machete" => {
            // a straight spine, a belly that swells towards a clipped point, and a black handle with a guard
            hilt.append(&tube(v(0.0, 0.0, butt), v(0.0, 0.0, from - 0.01), 0.016, 0.014, 12, POLYMER));
            hilt.append(&rounded_box(v(-0.003, -0.02, from - 0.014), v(0.003, 0.012, from + 0.002), 0.001, STEEL));
            let n = tip - from;
            let (mesh, lo, hi) = blade(
                &[(-0.022, from, 0.0004), (0.022, from, 0.0017), (0.022, tip - 0.07, 0.0017), (0.012, tip - 0.01, 0.0012), (-0.01, tip, 0.0002), (-0.027, from + n * 0.75, 0.0002), (-0.026, from + n * 0.3, 0.0002)],
                DULL_STEEL,
            );
            end.append(&mesh);
            (lo, hi)
        }
        "baseball bat" => {
            // a knob, a handle with tape on it, and a barrel swelling to a 67 mm rounded end
            hilt.append(&lathe(&[(butt, 0.022), (butt + 0.012, 0.0165), (butt + 0.025, 0.0145), (butt + 0.15, 0.0145), (from, 0.0155)], 16, MAPLE));
            hilt.append(&tube(v(0.0, 0.0, butt + 0.03), v(0.0, 0.0, butt + 0.2), 0.0152, 0.0152, 14, TAPE));
            end.append(&lathe(&[(from, 0.0155), (from + 0.12, 0.022), (from + 0.28, 0.0315), (tip - 0.06, 0.0335), (tip - 0.018, 0.031), (tip - 0.004, 0.022), (tip, 0.012)], 18, MAPLE));
            (v(-0.0335, -0.0335, from), v(0.0335, 0.0335, tip))
        }
        "cricket bat" => {
            // a cane handle bound in rubber, and a flat blade of willow with a ridge down its back
            hilt.append(&lathe(&[(butt, 0.0135), (butt + 0.01, 0.0125), (from, 0.0125)], 12, TAPE));
            hilt.append(&tube(v(0.0, 0.0, from - 0.06), v(0.0, 0.0, from), 0.0125, 0.0125, 12, CANE));
            end.append(&rounded_box(v(-0.054, -0.014, from), v(0.054, 0.014, tip), 0.006, WILLOW));
            end.append(&rounded_box(v(-0.03, 0.0, from + 0.03), v(0.03, 0.022, tip - 0.1), 0.01, WILLOW));
            end.append(&tube(v(0.0, 0.0, from - 0.03), v(0.0, 0.0, from + 0.14), 0.0125, 0.0125, 12, CANE));
            (v(-0.054, -0.014, from), v(0.054, 0.022, tip))
        }
        "rolling pin" => {
            // a plain beech roller with a handle at each end, held by one
            hilt.append(&lathe(&[(butt, 0.012), (butt + 0.01, 0.0155), (from - 0.01, 0.0155), (from, 0.0125)], 14, BEECH));
            end.append(&lathe(&[(from, 0.0125), (from + 0.004, 0.026), (tip - 0.1 - 0.004, 0.026), (tip - 0.1, 0.0125), (tip - 0.09, 0.0155), (tip - 0.012, 0.0155), (tip, 0.012)], 18, BEECH));
            (v(-0.026, -0.026, from), v(0.026, 0.026, tip))
        }
        "frying pan" => {
            // a handle of cast iron with a loop to hang it by, flaring into a pan 26 cm across and 4 cm deep
            hilt.append(&lathe(&[(butt, 0.0085), (butt + 0.01, 0.011), (from - 0.02, 0.0125), (from, 0.014)], 12, IRON));
            let (centre, radius) = (from + 0.13, 0.13);
            end.append(&tube(v(0.0, -0.0225, centre), v(0.0, 0.0225, centre), radius * 0.88, radius, 28, IRON));
            end.append(&tube(v(0.0, 0.0205, centre), v(0.0, 0.0215, centre), radius - 0.008, radius - 0.008, 28, Material::new(Vec3::new(0.025, 0.025, 0.028), 0.75, 0.3, Surface::Metal)));
            end.append(&rounded_box(v(-0.016, -0.012, from - 0.002), v(0.016, 0.012, from + 0.03), 0.006, IRON));
            (v(-radius, -0.0225, from), v(radius, 0.0225, centre + radius))
        }
        "garden spade" => {
            // an ash shaft with a D handle at the top, and a plate of steel with a step at its top for the foot
            hilt.append(&tube(v(0.0, 0.0, butt + 0.02), v(0.0, 0.0, from + 0.02), 0.016, 0.016, 12, ASH));
            hilt.append(&tube(v(-0.07, 0.0, butt), v(0.07, 0.0, butt), 0.016, 0.016, 12, ASH));
            for side in [-0.07, 0.07] {
                hilt.append(&tube(v(side, 0.0, butt), v(side * 0.3, 0.0, butt + 0.12), 0.015, 0.016, 10, ASH));
            }
            end.append(&rounded_box(v(-0.095, -0.0017, from + 0.03), v(0.095, 0.0017, tip), 0.001, STEEL));
            end.append(&tube(v(0.0, 0.0, from - 0.02), v(0.0, 0.0, from + 0.12), 0.019, 0.022, 12, STEEL));
            end.append(&rounded_box(v(-0.095, -0.004, from + 0.03), v(0.095, 0.0, from + 0.05), 0.002, STEEL));
            (v(-0.095, -0.012, from - 0.02), v(0.095, 0.012, tip))
        }
        "mop" => {
            // cotton strings gathered in a socket, splayed as they hang
            const SOCKET: Material = Material::new(Vec3::new(0.02, 0.09, 0.32), 0.5, 0.0, Surface::Plain);
            const COTTON: Material = Material::new(Vec3::new(0.72, 0.7, 0.64), 0.95, 0.0, Surface::Plain);
            hilt.append(&tube(v(0.0, 0.0, -tool.butt), v(0.0, 0.0, tool.end_from), 0.012, 0.012, 10, ASH));
            end.append(&tube(v(0.0, 0.0, tool.end_from - 0.03), v(0.0, 0.0, tool.end_from + 0.04), 0.022, 0.034, 12, SOCKET));
            for k in 0..34 {
                let (round, out) = (k as f32 * 2.399, 0.025 + 0.085 * ((k * 7 % 11) as f32 / 11.0));
                let way = v(round.cos(), round.sin(), 0.0);
                let knee = way * out * 0.7 + Vec3::Z * (tool.end_from + 0.09);
                end.append(&tube(way * 0.018 + Vec3::Z * (tool.end_from + 0.03), knee, 0.006, 0.0055, 5, COTTON));
                end.append(&tube(knee, way * out + Vec3::Z * (tool.tip - 0.02 * (k % 3) as f32), 0.0055, 0.005, 5, COTTON));
            }
            (v(-0.1, -0.1, tool.end_from), v(0.1, 0.1, tool.tip))
        }
        "garden fork" => {
            hilt.append(&tube(v(0.0, 0.0, butt + 0.02), v(0.0, 0.0, from + 0.02), 0.016, 0.016, 12, ASH));
            hilt.append(&tube(v(-0.07, 0.0, butt), v(0.07, 0.0, butt), 0.016, 0.016, 12, ASH));
            for side in [-0.07, 0.07] {
                hilt.append(&tube(v(side, 0.0, butt), v(side * 0.3, 0.0, butt + 0.12), 0.015, 0.016, 10, ASH));
            }
            end.append(&tube(v(0.0, 0.0, from - 0.02), v(0.0, 0.0, from + 0.1), 0.019, 0.022, 12, STEEL));
            end.append(&rounded_box(v(-0.1, -0.008, from + 0.08), v(0.1, 0.008, from + 0.1), 0.003, STEEL));
            // four flat tines 1.2 cm wide, tapering to points, 30 cm long
            for k in 0..4 {
                let x = (k as f32 - 1.5) * 0.0625;
                let corners = [v(x - 0.006, -0.0045, from + 0.1), v(x + 0.006, -0.0045, from + 0.1), v(x - 0.006, 0.0045, from + 0.1), v(x + 0.006, 0.0045, from + 0.1), v(x - 0.0015, -0.0015, tip), v(x + 0.0015, 0.0015, tip)];
                if let Some(hull) = Hull::from_points(&corners) {
                    end.append(&hull_mesh(&hull, STEEL, STEEL));
                }
            }
            (v(-0.1, -0.012, from - 0.02), v(0.1, 0.012, tip))
        }
        "wine bottle" => {
            bottle_neck(&mut hilt, butt, from);
            end.append(&lathe(&[(from, 0.0185), (from + 0.03, 0.026), (from + 0.055, 0.0365), (from + 0.07, 0.0375), (tip - 0.012, 0.0375), (tip - 0.002, 0.034), (tip, 0.028)], 20, GLASS));
            // a paper label round the middle of the body
            end.append(&tube(v(0.0, 0.0, from + 0.085), v(0.0, 0.0, from + 0.14), 0.0378, 0.0378, 20, LABEL));
            (v(-0.0375, -0.0375, from), v(0.0375, 0.0375, tip))
        }
        BROKEN_BOTTLE => {
            bottle_neck(&mut hilt, butt, from);
            // what's left of the body: the shoulder and a jagged ring where it broke
            end.append(&lathe(&[(from, 0.0185), (from + 0.03, 0.026), (from + 0.055, 0.0365), (from + 0.07, 0.0375)], 20, GLASS));
            let mut seed = 7u32;
            let mut teeth = Vec::new();
            for k in 0..9 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let a = k as f32 * std::f32::consts::TAU / 9.0;
                let (c, s) = (a.cos(), a.sin());
                let height = 0.02 + 0.03 * ((seed >> 16) as f32 / 65536.0);
                let next = a + std::f32::consts::TAU / 9.0;
                let (c2, s2) = (next.cos(), next.sin());
                let r = 0.0375;
                let base = from + 0.07;
                let points = [v(c * r, s * r, base), v(c2 * r, s2 * r, base), v(c * (r - 0.004), s * (r - 0.004), base), v(c2 * (r - 0.004), s2 * (r - 0.004), base), v((c + c2) * 0.5 * (r - 0.002), (s + s2) * 0.5 * (r - 0.002), base + height)];
                teeth.push(points);
            }
            for points in teeth {
                if let Some(hull) = Hull::from_points(&points) {
                    end.append(&hull_mesh(&hull, GLASS, GLASS));
                }
            }
            (v(-0.0375, -0.0375, from), v(0.0375, 0.0375, tip))
        }
        _ => return None,
    };
    Some((hilt, end, reach))
}

/// A wine bottle's neck from the lip to where the shoulder starts, with a foil over the cork.
fn bottle_neck(hilt: &mut MeshData, butt: f32, from: f32) {
    hilt.append(&lathe(&[(butt, 0.0145), (butt + 0.008, 0.0165), (butt + 0.016, 0.0145), (from - 0.02, 0.0145), (from, 0.0185)], 16, GLASS));
    hilt.append(&tube(Vec3::new(0.0, 0.0, butt - 0.004), Vec3::new(0.0, 0.0, butt + 0.045), 0.0175, 0.0175, 16, FOIL));
}

/// What the end of `tool` collides as, where a box wouldn't do: the pan is round and the bottle is a cylinder.
pub(crate) fn end_hull(tool: &HandTool, reach: (Vec3, Vec3)) -> Hull {
    let half = (reach.1 - reach.0) * 0.5;
    let prism = |axis: Vec3, radius: f32, long: f32, sides: usize| {
        let along = axis;
        let u = along.any_orthonormal_vector();
        let w = along.cross(u);
        let points: Vec<Vec3> = (0..sides)
            .flat_map(|i| {
                let a = i as f32 * std::f32::consts::TAU / sides as f32;
                let ring = u * a.cos() * radius + w * a.sin() * radius;
                [ring + along * long, ring - along * long]
            })
            .collect();
        Hull::from_points(&points)
    };
    match tool.name {
        "frying pan" => prism(Vec3::Y, half.x, half.y, 24),
        "wine bottle" | BROKEN_BOTTLE => prism(Vec3::Z, half.x, half.z, 16),
        _ => None,
    }
    .unwrap_or_else(|| Hull::cuboid(half))
}

/// The blow, N·s, that breaks a bottle: the impact (`ContactEvent::impact`, what it takes to stop the two closing) on its
/// body. A beer bottle dropped a meter and a half onto concrete breaks about half the time, at 5.4 m/s and a kilogram,
/// so this is the 5; swung at a head it meets with 10 or more. An estimate.
const BREAKS_AT: f32 = 5.0;

/// Wine bottles that have been hit hard enough break: the body goes to shards and wine and the neck stays in the hand
/// with its jagged end, which is then a weapon that stabs.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    spray(ctx, dt);
    for idx in 0..ctx.items.len() {
        let item = ctx.items[idx];
        let ItemKind::Tool(tool) = item.kind else { continue };
        if tool.name != "wine bottle" {
            continue;
        }
        let Some(body) = item.end.and_then(|e| ctx.objects.get(e)?.body) else { continue };
        let Some(hit) = ctx.world.contact_events().iter().filter(|e| (e.a == body || e.b == body) && e.impact >= BREAKS_AT).max_by(|a, b| a.impact.total_cmp(&b.impact)).copied() else { continue };
        let Some(b) = ctx.world.body(body) else { continue };
        let (place, velocity) = (b.transform(), b.linear_velocity);
        let mut rng = Rng::new(ctx.next_seed());
        // the body goes: wine thrown along where it was going and out of the break, and glass in pieces
        let away = if hit.a == body { -hit.normal } else { hit.normal };
        ctx.tools.puffs.throw(&mut rng, Stuff::Drink, hit.point, away, (1.2, 3.0), 70);
        ctx.gore.glass_dust(hit.point, away, 3.0, 40);
        for _ in 0..14 {
            let at = place.transform_point3(Vec3::new(rng.range(-0.03, 0.03), rng.range(-0.03, 0.03), rng.range(0.0, 0.1)));
            let half = Vec3::new(rng.range(0.01, 0.03), rng.range(0.0015, 0.0025), rng.range(0.01, 0.04));
            let shard = Body::new_dynamic(Shape::cuboid(half), 2500.0).with_position(at).with_rotation(glam::Quat::from_rotation_arc(Vec3::Y, rng.unit_vector())).with_friction(0.3);
            let id = ctx.spawn(shard, Material::GLASS_EDGE);
            if let Some(handle) = ctx.objects.get(id).and_then(|o| o.body).and_then(|h| ctx.world.body_mut(h)) {
                handle.linear_velocity = velocity * 0.4 + away * rng.range(0.5, 2.0) + rng.unit_vector() * 1.2;
                handle.angular_velocity = rng.unit_vector() * 12.0;
            }
        }
        if let Some(broken) = HAND_TOOLS.iter().find(|t| t.name == BROKEN_BOTTLE) {
            remake_end(ctx, idx, broken);
        }
    }
}

/// An extinguisher's charge, kg, and how fast it goes and how fast it's thrown. A 6 kg dry powder one empties in about
/// 15 s (manufacturers give 12 to 20), which is 0.4 kg/s, out of a horn at about 15 m/s, and so throws what it
/// sprays 4 to 6 m. A jet is thrust: 0.4 kg/s at 15 m/s pushes the can back with 6 N.
const CHARGE: f32 = 6.0;
const FLOW: f32 = 0.4;
const JET_SPEED: f32 = 15.0;
/// What each puff of the cloud stands for, kg: 0.4 kg/s at 60 steps a second is 6.7 g a step, so four of them.
const PUFF: f32 = 0.0017;
/// What the can's pressure is worth if it's opened all at once, kg of TNT: about 1.5 L of gas at 15 bar, which is
/// 1.5e6 Pa times 1.5e-3 m³ times ln 15, about 6 kJ, a gram and a half of TNT.
const BURST: f32 = 0.0015;

/// How much powder `item` has left, kg.
pub(crate) fn powder_left(ctx: &Context, item: Item) -> f32 {
    CHARGE - ctx.tools.sprayed.iter().find(|s| s.0 == item.object).map_or(0.0, |s| s.1)
}

/// A running extinguisher puts out a jet of powder along its horn, and is pushed back by it.
fn spray(ctx: &mut Context, dt: f32) {
    let Some((item, _)) = ctx.tools.spray else { return };
    let left = powder_left(ctx, item);
    if left <= 0.0 {
        return;
    }
    let Some(body) = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) else { return };
    let (horn, way, group) = (body.to_world(item.tip), body.rotation * Vec3::Z, body.collision_group);
    let Some(handle) = ctx.objects.get(item.object).and_then(|o| o.body) else { return };
    let used = (FLOW * dt).min(left);
    match ctx.tools.sprayed.iter_mut().find(|s| s.0 == item.object) {
        Some(s) => s.1 += used,
        None => ctx.tools.sprayed.push((item.object, used)),
    }
    let mut rng = Rng::new(ctx.next_seed());
    let count = (used / PUFF).round() as usize;
    for _ in 0..count {
        let mut puff = crate::puffs::Puff { stuff: Stuff::Powder, position: horn, velocity: rng.cone(way, 0.22) * JET_SPEED * rng.range(0.8, 1.1), radius: rng.range(0.03, 0.06), grow: 0.55, age: 0.0, life: rng.range(1.0, 2.2), color: glam::Vec4::new(0.94, 0.94, 0.92, 0.55), mass: PUFF, source: Some((handle, group)) };
        puff.position += way * rng.range(0.0, 0.2);
        ctx.tools.puffs.add(puff);
    }
    if let Some(handle) = ctx.objects.get(item.object).and_then(|o| o.body) {
        if let Some(b) = ctx.world.body_mut(handle) {
            b.wake();
            b.apply_force(-way * used / dt * JET_SPEED);
        }
    }
}

/// A bullet that's gone through the wall of an extinguisher opens it: the pressure and the powder go at once, in a
/// bang and a cloud, and the can is thrown off by the jet out of the hole.
pub(crate) fn shot(ctx: &mut Context, id: ObjectId, point: Vec3, dir: Vec3, depth: f32) {
    let Some(item) = ctx.items.iter().copied().find(|i| i.object == id && matches!(i.kind, ItemKind::Gun(g) if matches!(g.action, Action::Tool(ToolKind::Extinguisher)))) else { return };
    // a graze doesn't open a steel wall
    let left = powder_left(ctx, item);
    if depth < 0.002 || left <= 0.0 {
        return;
    }
    match ctx.tools.sprayed.iter_mut().find(|s| s.0 == id) {
        Some(s) => s.1 = CHARGE,
        None => ctx.tools.sprayed.push((id, CHARGE)),
    }
    ctx.explode(point, BURST);
    let mut rng = Rng::new(ctx.next_seed());
    for _ in 0..(left / PUFF).min(400.0) as usize {
        let out = rng.unit_vector();
        let puff = crate::puffs::Puff { stuff: Stuff::Powder, position: point + out * 0.05, velocity: out * rng.range(3.0, 14.0), radius: rng.range(0.05, 0.1), grow: 0.7, age: 0.0, life: rng.range(1.5, 3.0), color: glam::Vec4::new(0.94, 0.94, 0.92, 0.55), mass: PUFF, source: None };
        ctx.tools.puffs.add(puff);
    }
    // the powder leaves through the hole, at 40 m/s or so, and takes its momentum from the can
    if let Some(b) = ctx.objects.get(id).and_then(|o| o.body).and_then(|h| ctx.world.body_mut(h)) {
        b.wake();
        b.apply_impulse(dir * left * 40.0 * 0.5, point);
    }
}

/// A 6 kg extinguisher: a red can 13 cm across and 34 cm tall with a dome, hung from a carry handle, a black valve
/// head with a squeeze lever, a pressure gauge, and a hose to a horn 42 cm ahead. The hand holds the handle.
pub(crate) fn extinguisher_mesh(muzzle: f32) -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    let mut mesh = MeshData::default();
    mesh.append(&tube(v(0.0, -0.4, 0.0), v(0.0, -0.075, 0.0), 0.065, 0.065, 28, RED));
    mesh.append(&tube(v(0.0, -0.075, 0.0), v(0.0, -0.045, 0.0), 0.065, 0.03, 28, RED));
    mesh.append(&tube(v(0.0, -0.4, 0.0), v(0.0, -0.385, 0.0), 0.059, 0.059, 24, POLYMER));
    // the maker's label, white round the middle
    mesh.append(&tube(v(0.0, -0.3, 0.0), v(0.0, -0.16, 0.0), 0.0657, 0.0657, 28, WHITE_LABEL));
    mesh.append(&rounded_box(v(-0.03, -0.055, -0.04), v(0.03, 0.0, 0.05), 0.008, POLYMER));
    // the carry handle on its posts, and the lever under it
    mesh.append(&tube(v(0.0, 0.0, -0.08), v(0.0, 0.0, 0.07), 0.013, 0.013, 12, POLYMER));
    for z in [-0.08, 0.07] {
        mesh.append(&tube(v(0.0, -0.05, z), v(0.0, 0.0, z), 0.011, 0.011, 10, POLYMER));
    }
    mesh.append(&rounded_box(v(-0.009, -0.045, 0.0), v(0.009, -0.037, 0.1), 0.003, RED));
    // the gauge on the side of the head, and the safety pin with its ring
    mesh.append(&tube(v(0.03, -0.03, 0.0), v(0.045, -0.03, 0.0), 0.017, 0.017, 16, BRASS_GAUGE));
    mesh.append(&tube(v(-0.03, -0.02, 0.01), v(-0.06, -0.02, 0.01), 0.003, 0.003, 6, STEEL_PIN));
    // the hose, stiff, rising a little to the horn that flares at the end
    mesh.append(&tube(v(0.0, -0.025, 0.04), v(0.0, 0.055, muzzle - 0.12), 0.011, 0.011, 10, POLYMER));
    mesh.append(&tube(v(0.0, 0.055, muzzle - 0.12), v(0.0, 0.055, muzzle - 0.1), 0.012, 0.012, 10, POLYMER));
    mesh.append(&tube(v(0.0, 0.055, muzzle - 0.1), v(0.0, 0.055, muzzle), 0.014, 0.034, 18, POLYMER));
    (mesh, v(-0.07, -0.4, -0.08), v(0.07, 0.09, muzzle))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::ballistics::GUNS;
    use crate::items::spawn_item;
    use glam::Quat;
    use glengine_physics::Shape;

    /// A bottle thrown at a wall at `speed`: whether it broke, and how many bodies there are for it.
    fn thrown_at_a_wall(speed: f32) -> (bool, usize, usize) {
        let mut result = (false, 0, 0);
        crate::context::tests::with_test_context(|ctx| {
            ctx.world.gravity = Vec3::ZERO;
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(2.0, 2.0, 0.2))).with_position(Vec3::new(0.0, 0.0, -1.0)), Material::CONCRETE);
            let bottle = HAND_TOOLS.iter().find(|t| t.name == "wine bottle").unwrap();
            let item = spawn_item(ctx, ItemKind::Tool(bottle), Vec3::new(0.0, 0.0, 0.5), Quat::from_rotation_y(std::f32::consts::PI));
            let before = ctx.world.bodies().count();
            for id in [item.object, item.end.unwrap()] {
                let handle = ctx.objects.get(id).and_then(|o| o.body).unwrap();
                ctx.world.body_mut(handle).unwrap().linear_velocity = -Vec3::Z * speed;
            }
            let mut most_drink = 0;
            for _ in 0..90 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
                most_drink = most_drink.max(ctx.tools.puffs.list.len());
            }
            let kind = ctx.items[0].kind;
            result = (matches!(kind, ItemKind::Tool(t) if t.name == BROKEN_BOTTLE), ctx.world.bodies().count() - before, most_drink);
        });
        result
    }

    #[test]
    fn a_bottle_thrown_hard_breaks_into_shards_and_wine_and_leaves_its_neck_and_a_soft_knock_does_not() {
        let (broke, shards, drink) = thrown_at_a_wall(10.0);
        assert!(broke && shards >= 14 && drink > 20, "broke {broke}, {shards} new bodies, {drink} drops of wine");
        let (broke, shards, _) = thrown_at_a_wall(1.5);
        assert!(!broke && shards == 0, "a bump at 1.5 m/s broke it ({shards} new bodies)");
    }

    fn extinguisher_at(ctx: &mut Context, at: Vec3) -> Item {
        let gun = crate::tools::GADGETS.iter().find(|g| g.name == "fire extinguisher").unwrap();
        // pointing along -Z, with nothing to pull it down
        let item = spawn_item(ctx, ItemKind::Gun(gun), at, Quat::from_rotation_y(std::f32::consts::PI));
        ctx.objects.get(item.object).and_then(|o| o.body).and_then(|h| ctx.world.body_mut(h)).unwrap().gravity_scale = 0.0;
        item
    }

    fn run(ctx: &mut Context, steps: usize) {
        for _ in 0..steps {
            ctx.time += 1.0 / 60.0;
            ctx.step_physics(1.0 / 60.0);
        }
    }

    #[test]
    fn a_jet_of_powder_slides_a_cereal_box_across_the_floor_and_hardly_moves_a_person() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            // a packet of cereal, 0.3 kg, face on to it: a jet of 5 N is a little more than the 1.2 N that its friction holds it with
            let tin = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::new(0.1, 0.125, 0.03)), 200.0).with_position(Vec3::new(0.0, 0.625, -0.9)).with_friction(0.4), Material::WOOD);
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(0.4, 0.25, 0.4))).with_position(Vec3::new(0.0, 0.25, -0.9)).with_friction(0.4), Material::WOOD);
            let tin = ctx.objects.get(tin).and_then(|o| o.body).unwrap();
            let person = crate::human::spawn_human(ctx, Vec3::new(1.5, 0.0, -1.5), 0.0, 1.75, 75.0);
            run(ctx, 20);
            let (tin_from, person_from) = (ctx.world.body(tin).unwrap().position, ctx.humans[person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).unwrap().position);
            let item = extinguisher_at(ctx, Vec3::new(0.0, 0.57, 0.0));
            ctx.tools.spray = Some((item, usize::MAX));
            for _ in 0..120 {
                ctx.tools.spray = Some((item, usize::MAX));
                run(ctx, 1);
            }
            let moved = ctx.world.body(tin).unwrap().position.distance(tin_from);
            assert!(moved > 0.3, "the box moved {moved:.2} m, {} puffs, {} kg left, can at {:?}", ctx.tools.puffs.list.len(), powder_left(ctx, item), ctx.world.body(ctx.objects.get(item.object).and_then(|o| o.body).unwrap()).unwrap().position);
            // and a person standing in the same jet
            ctx.world.body_mut(ctx.objects.get(item.object).and_then(|o| o.body).unwrap()).unwrap().position = Vec3::new(1.5, 0.57, 0.0);
            ctx.world.body_mut(ctx.objects.get(item.object).and_then(|o| o.body).unwrap()).unwrap().linear_velocity = Vec3::ZERO;
            for _ in 0..90 {
                ctx.tools.spray = Some((item, usize::MAX));
                run(ctx, 1);
            }
            let there = ctx.humans[person].parts.first().and_then(|&p| ctx.objects.get(p)?.body).and_then(|b| ctx.world.body(b)).unwrap().position;
            assert!(there.distance(person_from) < 0.1, "the person was moved {:.2} m", there.distance(person_from));
            assert!(powder_left(ctx, item) < CHARGE - 1.0, "{} kg left", powder_left(ctx, item));
        });
    }

    #[test]
    fn a_shot_extinguisher_bursts_into_a_cloud_and_is_thrown_off() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let item = extinguisher_at(ctx, Vec3::new(0.0, 1.0, -4.0));
            ctx.objects.get(item.object).and_then(|o| o.body).and_then(|h| ctx.world.body_mut(h)).unwrap().gravity_scale = 1.0;
            let rifle = GUNS.iter().find(|g| g.name == "5.56 rifle").unwrap();
            ctx.fire(rifle.round, Vec3::new(0.0, 1.05, 0.0), Vec3::NEG_Z, 1.0);
            let mut most = 0;
            for _ in 0..60 {
                run(ctx, 1);
                most = most.max(ctx.tools.puffs.list.len());
            }
            let speed = ctx.objects.get(item.object).and_then(|o| o.body).and_then(|h| ctx.world.body(h)).unwrap().linear_velocity.length();
            assert!(powder_left(ctx, item) <= 0.0 && most > 200 && speed > 3.0, "left {} kg, {most} puffs, the can at {speed:.1} m/s", powder_left(ctx, item));
        });
    }
}
