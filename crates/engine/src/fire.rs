//! A petrol bomb and the fire it makes: a bottle with a rag in its neck that's lit and thrown, breaks where it lands and
//! leaves a pool of petrol burning. The pool throws up flames and smoke, lights what's round it, burns anyone standing in
//! it and sets them alight, and is put out by a fire extinguisher's powder or when the petrol's used. This is only a
//! pool: what's in it doesn't catch (see the report), and at most `MOST_POOLS` and `MOST_ALIGHT` burn at once.

use crate::context::Context;
use crate::items::Item;
use crate::meshing::{rounded_box, tube};
use crate::puffs::Stuff;
use crate::tools::ToolInput;
use crate::injury::Harm;
use glam::Vec3;
use glengine_physics::{Body, Rng, Shape};
use glengine_render::{Material, MeshData, PointLight, Surface};

const BOTTLE: Material = Material::new(Vec3::new(0.2, 0.1, 0.04), 0.08, 0.0, Surface::Glass);
const RAG: Material = Material::new(Vec3::new(0.75, 0.72, 0.62), 0.95, 0.0, Surface::Plain);
const PETROL: Material = Material::new(Vec3::new(0.62, 0.5, 0.1), 0.1, 0.0, Surface::Glass);

/// What a bottle of 0.75 L holds, and the film it spreads in on a floor, m, which makes a pool 0.69 m in radius. A cupful
/// of petrol makes a puddle of about a millimeter; the half millimeter is an estimate for a smooth floor.
pub const FUEL: f32 = 0.75;
const FILM: f32 = 0.0005;
/// How fast the liquid burns away, m/s: 3.3 mm a minute for a pool of petrol, which has the film of half a millimeter gone in 9 s.
const REGRESSION: f32 = 5.5e-5;
/// How high the flames are over a pool as wide as this one: about three times its width for petrol, more than it is on a
/// still day, so this is a cautious one (an estimate), m.
const FLAME_HEIGHT: f32 = 1.2;
/// How long skin in the flames takes to burn, s: at 100 kW/m² (what a pool fire gives to what's in it) a second degree burn
/// takes about a second, and the share of it that's sooner or later than that goes with the clothes.
const BURNS_AFTER: f32 = 0.8;
/// How long someone has to stand in the flames for their clothes to catch, and how long they burn for without more, s.
const CATCHES_AFTER: f32 = 1.0;
const ALIGHT_FOR: f32 = 15.0;
/// What a burning person's skin gets of what a pool gives, as clothes burn at less than a pool does.
const CLOTHES_BURN: f32 = 0.5;
/// How long skin in the flames takes to go from red to black, s: black at about six seconds in a pool's flames and twice that
/// in burning clothes, which with the rest is the ten seconds or so a person alight takes to burn. An estimate.
const CHARS_AFTER: f32 = 6.0;
/// What share of the body's skin burnt through to blisters or worse kills, as a share of its area. About two in five: adults
/// burnt over 40% of their body survive about half the time even in a burns unit (American Burn Association figures; the Baux
/// score), and more rarely without one.
const FATAL_BURN: f32 = 0.4;
/// The pain a burn adds to someone a second, on the scale `Mind::pain` is on. An estimate.
const SCORCHES: f32 = 0.9;
/// How long someone alight runs before they drop and roll, s: people on fire run for a few seconds before it's put to them
/// that they should stop (an estimate).
pub(crate) const RUNS_FOR: f32 = 4.0;
pub const MOST_POOLS: usize = 12;
pub const MOST_ALIGHT: usize = 8;
/// A bottle breaks at a lighter blow than a wine bottle does, with thinner glass, N·s.
const BREAKS_AT: f32 = 3.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pool {
    pub(crate) center: Vec3,
    pub(crate) radius: f32,
    reach: f32,
    pub(crate) fuel: f32,
    full: f32,
    age: f32,
    scorched: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Alight {
    pub(crate) human: usize,
    /// How long their clothes have yet to burn, s: nothing when they aren't alight.
    pub(crate) left: f32,
    /// How long each part of them has been in flames, or been burnt by their clothes.
    pub(crate) exposed: [f32; 16],
    pub(crate) in_flames: f32,
    /// How long since their burns were last put on the skin, s.
    since: f32,
}

#[derive(Default)]
pub(crate) struct Fire {
    pub(crate) pools: Vec<Pool>,
    pub(crate) alight: Vec<Alight>,
    /// The petrol bombs that have been lit, which are thrown or dropped when the button's let go.
    pub(crate) lit: Vec<crate::context::ObjectId>,
}

impl Fire {
    /// Spills a pool at `center`.
    pub(crate) fn spill(&mut self, center: Vec3, litres: f32) {
        let reach = (litres * 1e-3 / (std::f32::consts::PI * FILM)).sqrt();
        if self.pools.len() >= MOST_POOLS {
            self.pools.remove(0);
        }
        self.pools.push(Pool { center, radius: 0.0, reach, fuel: litres, full: litres, age: 0.0, scorched: false });
    }

    pub fn pools_burning(&self) -> usize {
        self.pools.len()
    }

    pub fn alight_now(&self) -> usize {
        self.alight.iter().filter(|a| a.left > 0.0).count()
    }
}

pub(crate) fn mesh() -> (MeshData, Vec3, Vec3) {
    let v = Vec3::new;
    // a 750 mL bottle held by its body, neck forward, with a strip of cloth stuffed in the neck and hanging out of it
    let mut mesh = MeshData::default();
    let axis = |at: f32, r: f32, to: f32, r2: f32, material: Material| tube(v(0.0, 0.0, at), v(0.0, 0.0, to), r, r2, 18, material);
    mesh.append(&axis(-0.1, 0.034, -0.095, 0.03, BOTTLE));
    mesh.append(&axis(-0.095, 0.0375, 0.07, 0.0375, BOTTLE));
    mesh.append(&axis(0.07, 0.0375, 0.1, 0.0185, BOTTLE));
    mesh.append(&axis(0.1, 0.0145, 0.17, 0.0145, BOTTLE));
    mesh.append(&axis(0.17, 0.0165, 0.178, 0.0145, BOTTLE));
    // the petrol in it, a shade lighter than the glass, seen through its side
    mesh.append(&axis(-0.092, 0.0345, 0.06, 0.0345, PETROL));
    // the rag, tucked in and hanging out, with its end fraying
    mesh.append(&tube(v(0.0, 0.0, 0.14), v(0.0, 0.02, 0.215), 0.007, 0.006, 8, RAG));
    mesh.append(&rounded_box(v(-0.004, 0.012, 0.21), v(0.004, 0.04, 0.222), 0.002, RAG));
    (mesh, v(-0.04, -0.04, -0.1), v(0.04, 0.04, 0.2))
}

/// Where the rag's end is on a bottle, in its item's space: the flame stands there.
fn rag(item: Item) -> Vec3 {
    item.grip + Vec3::new(0.0, 0.04, 0.226)
}

/// What the mouse does with a petrol bomb in hand: the lighter's flicked on the rag with the button, and letting go of it throws.
pub(crate) fn work(ctx: &mut Context, item: Item, input: ToolInput) {
    let lit = ctx.tools.fire.lit.contains(&item.object);
    if input.primary_pressed && !lit {
        ctx.tools.fire.lit.push(item.object);
    }
    if lit && !input.primary {
        let speed = (6.0 + 2.5 * input.flick).clamp(6.0, 26.0);
        ctx.tools.heavy.throw = Some((item, speed));
    }
}

pub(crate) fn status(ctx: &Context, item: Item) -> String {
    if ctx.tools.fire.lit.contains(&item.object) {
        "rag alight: let go of LMB to throw, flick the mouse for distance".into()
    } else {
        "LMB light the rag, release to throw".into()
    }
}

/// A frame of the fire: bombs that are lit, break, pools that burn, people that catch.
pub(crate) fn step(ctx: &mut Context, dt: f32) {
    if ctx.tools.fire.pools.is_empty() && ctx.tools.fire.alight.is_empty() && ctx.tools.fire.lit.is_empty() && !ctx.items.iter().any(|i| is_bomb(*i)) {
        return;
    }
    bombs(ctx);
    let mut rng = Rng::new(ctx.next_seed());
    pools(ctx, dt, &mut rng);
    people(ctx, dt, &mut rng);
}

fn is_bomb(item: Item) -> bool {
    matches!(item.kind, crate::ItemKind::Gun(g) if matches!(g.action, crate::ballistics::Action::Tool(crate::tools::ToolKind::Firebomb)))
}

fn bombs(ctx: &mut Context) {
    let mut rng = Rng::new(ctx.next_seed());
    for item in ctx.items.clone().into_iter().filter(|i| is_bomb(*i)) {
        let Some(handle) = ctx.objects.get(item.object).and_then(|o| o.body) else { continue };
        let Some(body) = ctx.world.body(handle) else { continue };
        let (place, velocity) = (body.transform(), body.linear_velocity);
        let lit = ctx.tools.fire.lit.contains(&item.object);
        if lit {
            let at = place.transform_point3(rag(item));
            let size = rng.range(0.012, 0.022);
            ctx.tools.puffs.flame(&mut rng, at, size, 0.14, 0.5);
            ctx.extra_lights.push(PointLight { position: at, radius: 3.0, color: Vec3::new(1.0, 0.55, 0.2), intensity: 0.7 });
        }
        let Some(hit) = ctx.world.contact_events().iter().filter(|e| (e.a == handle || e.b == handle) && e.impact >= BREAKS_AT).max_by(|a, b| a.impact.total_cmp(&b.impact)).copied() else { continue };
        // it breaks: glass and what was in it
        let other = if hit.a == handle { hit.b } else { hit.a };
        let away = if hit.a == handle { -hit.normal } else { hit.normal };
        for _ in 0..10 {
            let at = place.transform_point3(Vec3::new(rng.range(-0.03, 0.03), rng.range(-0.03, 0.03), rng.range(-0.08, 0.1)));
            let half = Vec3::new(rng.range(0.01, 0.03), rng.range(0.0015, 0.0025), rng.range(0.01, 0.04));
            let shard = Body::new_dynamic(Shape::cuboid(half), 2500.0).with_position(at).with_rotation(glam::Quat::from_rotation_arc(Vec3::Y, rng.unit_vector())).with_friction(0.3);
            let id = ctx.spawn(shard, Material::GLASS_EDGE);
            if let Some(b) = ctx.objects.get(id).and_then(|o| o.body).and_then(|h| ctx.world.body_mut(h)) {
                b.linear_velocity = velocity * 0.3 + away * rng.range(0.5, 2.0) + rng.unit_vector();
                b.angular_velocity = rng.unit_vector() * 12.0;
            }
        }
        ctx.gore.glass_dust(hit.point, away, 3.0, 20);
        ctx.items.retain(|i| i.object != item.object);
        ctx.despawn(item.object);
        ctx.tools.fire.lit.retain(|&o| o != item.object);
        if !lit {
            continue;
        }
        // the petrol goes up in a flash and lands burning: a pool where it lands, on whoever it lands on
        let floor = ctx.world.raycast(hit.point + Vec3::Y * 0.1, -Vec3::Y, 4.0).map_or(hit.point, |h| h.point);
        ctx.tools.fire.spill(floor + Vec3::Y * 0.01, FUEL);
        ctx.tools.puffs.throw(&mut rng, Stuff::Flame, hit.point, away + Vec3::Y * 0.5, (1.0, 4.0), 14);
        if let Some(h) = ctx.object_of(other).and_then(|id| ctx.human_of(id)) {
            ignite(ctx, h);
        }
    }
}

/// How long someone's clothes have been burning, s, if they are.
pub(crate) fn burning_for(ctx: &Context, human: usize) -> Option<f32> {
    ctx.tools.fire.alight.iter().find(|a| a.human == human && a.left > 0.0).map(|a| ALIGHT_FOR - a.left)
}

/// Sets someone's clothes alight.
pub(crate) fn ignite(ctx: &mut Context, human: usize) {
    let fire = &mut ctx.tools.fire;
    if let Some(a) = fire.alight.iter_mut().find(|a| a.human == human) {
        a.left = ALIGHT_FOR;
        a.in_flames = CATCHES_AFTER;
    } else if fire.alight.iter().filter(|a| a.left > 0.0).count() < MOST_ALIGHT {
        fire.alight.push(Alight { human, left: ALIGHT_FOR, exposed: [0.0; 16], in_flames: CATCHES_AFTER, since: 0.0 });
    }
}

fn pools(ctx: &mut Context, dt: f32, rng: &mut Rng) {
    let list = std::mem::take(&mut ctx.tools.fire.pools);
    for mut p in list {
        p.age += dt;
        p.radius = p.reach * (p.age / 0.4).min(1.0).sqrt();
        let area = std::f32::consts::PI * p.radius * p.radius;
        // what's burnt, litres: the area times how far down the surface goes
        p.fuel -= area * REGRESSION * dt * 1000.0;
        // and powder over it smothers it
        let powder = ctx.tools.puffs.thickness(p.center + Vec3::Y * 0.4, p.reach + 0.3);
        if powder > 0.003 {
            p.fuel -= 0.4 * dt * (powder / 0.003).min(4.0);
        }
        if p.fuel <= 0.0 {
            continue;
        }
        let share = (p.fuel / p.full).clamp(0.0, 1.0).sqrt();
        // the floor under it is black once it has spread
        if !p.scorched && p.age >= 0.5 {
            p.scorched = true;
            ctx.gore.scorch(p.center, Vec3::Y, p.radius * 1.3);
        }
        // tongues of flame, taller in the middle of the pool than at its edge, all standing on the floor: one fire, not sprites
        let flames = ((area * 3.0).ceil() as usize).min(5);
        for _ in 0..flames {
            let out = rng.range(0.0, 1.0).sqrt();
            let spot = p.center + Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)).normalize_or_zero() * p.radius * out;
            let size = rng.range(0.1, 0.17) * (1.2 - 0.5 * out) * (0.4 + 0.6 * share);
            let life = rng.range(0.5, 0.8);
            ctx.tools.puffs.flame(rng, spot + Vec3::Y * size * 2.0, size, life, FLAME_HEIGHT * share * 1.1);
        }
        // the smoke starts where the flames end
        if rng.range(0.0, 1.0) < 0.3 {
            let up = p.center + Vec3::Y * FLAME_HEIGHT * 0.9 * share + Vec3::new(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)) * p.radius * 0.4;
            ctx.tools.puffs.throw(rng, Stuff::Smoke, up, Vec3::Y, (0.4, 1.2), 1);
        }
        // the light gutters: a slow swell and a quick shiver on top, not the same from one frame to the next
        let t = ctx.time;
        let flicker = 0.8 + 0.12 * (t * 7.0 + p.center.x * 13.0).sin() + 0.08 * (t * 19.0 + p.center.z * 7.0).sin() + 0.1 * rng.range(0.0, 1.0);
        ctx.extra_lights.push(PointLight { position: p.center + Vec3::Y * 0.5, radius: 5.0 + p.radius * 3.0, color: Vec3::new(1.0, 0.5, 0.16), intensity: 3.0 * share * flicker });
        ctx.tools.fire.pools.push(p);
    }
}

/// Anyone with a part of them in a pool's flames is burning: their skin there, then all of them as their clothes go up.
fn people(ctx: &mut Context, dt: f32, rng: &mut Rng) {
    let pools = ctx.tools.fire.pools.clone();
    for h in 0..ctx.humans.len() {
        let mut hot = [false; 16];
        let mut any = false;
        if !pools.is_empty() {
            for piece in &ctx.humans[h].flesh.pieces {
                let Some(at) = ctx.objects.get(piece.object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)).map(|b| b.position) else { continue };
                if pools.iter().any(|p| {
                    let (dx, dz) = (at.x - p.center.x, at.z - p.center.z);
                    dx * dx + dz * dz <= (p.radius + 0.08).powi(2) && (-0.2..FLAME_HEIGHT).contains(&(at.y - p.center.y))
                }) {
                    hot[piece.segment] = true;
                    any = true;
                }
            }
        }
        let known = ctx.tools.fire.alight.iter().position(|a| a.human == h);
        if known.is_none() && !any {
            continue;
        }
        let k = known.unwrap_or_else(|| {
            ctx.tools.fire.alight.push(Alight { human: h, left: 0.0, exposed: [0.0; 16], in_flames: 0.0, since: 0.0 });
            ctx.tools.fire.alight.len() - 1
        });
        let a = &mut ctx.tools.fire.alight[k];
        a.in_flames = if any { a.in_flames + dt } else { (a.in_flames - dt).max(0.0) };
        if a.in_flames >= CATCHES_AFTER && a.left <= 0.0 && ctx.humans[h].vitals.alive {
            a.left = ALIGHT_FOR;
        }
        let burning = a.left > 0.0;
        a.left = (a.left - dt).max(0.0);
        let mut burnt = Vec::new();
        for segment in 0..16 {
            let rate = if hot[segment] { 1.0 } else if burning { CLOTHES_BURN } else { -0.2 };
            let before = a.exposed[segment];
            a.exposed[segment] = (before + rate * dt).max(0.0);
            if before < BURNS_AFTER && a.exposed[segment] >= BURNS_AFTER {
                burnt.push(segment);
            }
        }
        let on_fire = burning || any;
        a.since += dt;
        let sync = a.since >= 0.4;
        if sync {
            a.since = 0.0;
        }
        let levels = a.exposed;
        let done = a.left <= 0.0 && !any && a.exposed.iter().all(|&e| e <= 0.0);
        for segment in burnt {
            let time = ctx.time;
            let skin = ctx.humans[h].skin_of(segment);
            ctx.humans[h].injure(skin, Harm::Burned, time);
            // the skin there goes red
            let flesh = &mut ctx.humans[h].flesh;
            let pieces: Vec<usize> = (0..flesh.pieces.len()).filter(|&p| flesh.pieces[p].segment == segment).collect();
            for p in pieces {
                if let Some(body) = ctx.objects.get(ctx.humans[h].flesh.pieces[p].object).and_then(|o| o.body).and_then(|b| ctx.world.body(b)) {
                    let rest = ctx.humans[h].flesh.to_rest(p, body, body.position);
                    ctx.humans[h].flesh.bruise(p, rest, 0.6);
                }
            }
            ctx.skin_stained = true;
        }
        if sync {
            // the burns climb the skin and the clothes as the flames go over them, a few times a second
            let flesh = &mut ctx.humans[h].flesh;
            for (segment, exposed) in levels.iter().enumerate() {
                if *exposed > 0.0 {
                    flesh.burn(segment, exposed / CHARS_AFTER);
                }
            }
            ctx.skin_stained = true;
            if ctx.humans[h].vitals.alive && ctx.humans[h].flesh.burnt_area() >= FATAL_BURN {
                ctx.humans[h].vitals.die("burns");
            }
        }
        if on_fire && ctx.humans[h].vitals.alive {
            let mind = &mut ctx.humans[h].mind;
            mind.pain = (mind.pain + SCORCHES * dt).min(5.0);
        }
        if burning {
            // flames on them wherever they are, a few a step
            let parts: Vec<_> = ctx.humans[h].flesh.pieces.iter().filter_map(|p| ctx.objects.get(p.object)?.body).filter_map(|b| ctx.world.body(b).map(|b| b.position)).collect();
            if !parts.is_empty() {
                for _ in 0..3 {
                    let at = parts[(rng.range(0.0, parts.len() as f32) as usize).min(parts.len() - 1)];
                    let size = rng.range(0.07, 0.12);
                    let life = rng.range(0.4, 0.7);
                    ctx.tools.puffs.flame(rng, at + Vec3::Y * 0.05, size, life, 1.2);
                }
                if rng.range(0.0, 1.0) < 0.25 {
                    let at = parts[0] + Vec3::Y * 0.8;
                    ctx.tools.puffs.throw(rng, Stuff::Smoke, at, Vec3::Y, (0.3, 1.0), 1);
                }
                ctx.extra_lights.push(PointLight { position: parts[0] + Vec3::Y * 0.4, radius: 4.0, color: Vec3::new(1.0, 0.55, 0.2), intensity: 1.2 });
            }
        }
        if done {
            ctx.tools.fire.alight.swap_remove(k);
        }
    }
    // people who've gone from the world's list
    let people = ctx.humans.len();
    ctx.tools.fire.alight.retain(|a| a.human < people);
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::items::spawn_item;
    use crate::tools::GADGETS;
    use crate::ItemKind;
    use glam::Quat;

    fn run(ctx: &mut Context, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            ctx.time += 1.0 / 60.0;
            ctx.step_physics(1.0 / 60.0);
        }
    }

    fn ground(ctx: &mut Context) {
        ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
    }

    #[test]
    fn a_pool_of_petrol_burns_for_about_nine_seconds_and_burns_who_stands_in_it_and_not_who_stands_off() {
        crate::context::tests::with_test_context(|ctx| {
            ground(ctx);
            let near = crate::human::spawn_human(ctx, Vec3::new(0.0, 0.0, 0.0), 0.0, 1.75, 75.0);
            let far = crate::human::spawn_human(ctx, Vec3::new(3.0, 0.0, 0.0), 0.0, 1.75, 75.0);
            run(ctx, 0.5);
            ctx.tools.fire.spill(Vec3::new(0.0, 0.01, 0.0), FUEL);
            run(ctx, 3.0);
            let burns = |ctx: &Context, h: usize| ctx.humans[h].injuries.iter().filter(|i| i.harm == Harm::Burned).count();
            assert!(burns(ctx, near) >= 2 && burns(ctx, far) == 0, "{} burns on one in it, {} on one 3 m off", burns(ctx, near), burns(ctx, far));
            assert!(ctx.tools.fire.alight.iter().any(|a| a.human == near && a.left > 0.0), "they hadn't caught");
            assert!(ctx.humans[near].mind.pain > 1.0, "pain {}", ctx.humans[near].mind.pain);
            // the pool's life
            let mut gone = None;
            for step in 0..1200 {
                run(ctx, 1.0 / 60.0);
                if ctx.tools.fire.pools.is_empty() {
                    gone = Some(3.0 + step as f32 / 60.0);
                    break;
                }
            }
            assert!(gone.is_some_and(|t| (7.0..13.0).contains(&t)), "the pool burnt out after {gone:?} s");
        });
    }

    #[test]
    fn however_many_are_spilt_only_a_dozen_pools_burn_and_the_flames_stay_bounded() {
        crate::context::tests::with_test_context(|ctx| {
            ground(ctx);
            for k in 0..40 {
                ctx.tools.fire.spill(Vec3::new(k as f32 * 0.5, 0.01, 0.0), FUEL);
            }
            let mut most = 0;
            for _ in 0..240 {
                run(ctx, 1.0 / 60.0);
                most = most.max(ctx.tools.puffs.list.len());
            }
            assert!(ctx.tools.fire.pools.len() <= MOST_POOLS && most <= crate::puffs::MOST, "{} pools, {most} puffs", ctx.tools.fire.pools.len());
        });
    }

    #[test]
    fn an_extinguisher_put_on_a_pool_puts_it_out_in_a_fraction_of_the_time() {
        crate::context::tests::with_test_context(|ctx| {
            ground(ctx);
            ctx.tools.fire.spill(Vec3::new(0.0, 0.01, -1.0), FUEL);
            let gun = GADGETS.iter().find(|g| g.name == "fire extinguisher").unwrap();
            let can = spawn_item(ctx, ItemKind::Gun(gun), Vec3::new(0.0, 0.6, 0.3), Quat::from_rotation_y(std::f32::consts::PI));
            ctx.objects.get(can.object).and_then(|o| o.body).and_then(|h| ctx.world.body_mut(h)).unwrap().gravity_scale = 0.0;
            let mut out = None;
            for step in 0..(8.0 * 60.0) as usize {
                ctx.tools.spray = Some((can, usize::MAX));
                run(ctx, 1.0 / 60.0);
                if ctx.tools.fire.pools.is_empty() {
                    out = Some(step as f32 / 60.0);
                    break;
                }
            }
            assert!(out.is_some_and(|t| t < 5.0), "put out after {out:?} s");
        });
    }

    #[test]
    fn a_lit_petrol_bomb_breaks_where_it_lands_and_burns_but_an_unlit_one_only_breaks() {
        let thrown = |lit: bool| {
            let mut result = (0, 0);
            crate::context::tests::with_test_context(|ctx| {
                ground(ctx);
                ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(3.0, 3.0, 0.2))).with_position(Vec3::new(0.0, 3.0, -6.2)), Material::CONCRETE);
                let gun = GADGETS.iter().find(|g| g.name == "petrol bomb").unwrap();
                let item = spawn_item(ctx, ItemKind::Gun(gun), Vec3::new(0.0, 1.5, 0.0), Quat::IDENTITY);
                if lit {
                    ctx.tools.fire.lit.push(item.object);
                }
                let handle = ctx.objects.get(item.object).and_then(|o| o.body).unwrap();
                ctx.world.body_mut(handle).unwrap().linear_velocity = Vec3::new(0.0, 1.0, -14.0);
                run(ctx, 1.0);
                result = (ctx.tools.fire.pools.len(), ctx.items.len());
            });
            result
        };
        assert_eq!(thrown(true), (1, 0), "a lit one: pools and what's left of it");
        assert_eq!(thrown(false), (0, 0), "an unlit one");
    }
}
