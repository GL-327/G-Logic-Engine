//! Blood carried about: whatever stands or lies in it comes away with some, prints it with the next steps or streaks it along
//! as it's dragged, fainter each time until there's none left.

use crate::context::{Context, ObjectId};
use crate::gore::Print;
use glam::{Mat3, Vec3};
use glengine_physics::{BodyHandle, Shape};

/// How deep a film of blood wet skin or a sole comes away with, m, over the share of its widest side that touches (estimates).
const CLINGS: f32 = 1e-4;
const TOUCHES: f32 = 0.45;
/// What's left behind each time something comes down on a clean floor and up again, of what it carried (an estimate).
const PRINTED: f32 = 0.42;
/// A streak is laid in lengths of this, m.
const LENGTH: f32 = 0.05;
/// A hand, and a foot, that's gone further than this without coming up is sliding, m. A step's foot skims in over the last
/// quarter of a metre with next to no weight on it, and marks nothing till it stops.
const SLIDES: [f32; 2] = [0.09, 0.35];
/// Faster than this over what it's on it isn't pressed there yet, m/s.
const PRESSED: f32 = 0.4;

/// The blood something's carrying on it.
pub(crate) struct Carried {
    body: BodyHandle,
    /// m³, and the most it could.
    blood: f32,
    most: f32,
    /// How wide a streak it leaves, m.
    wide: f32,
    /// A foot or a hand: how it was last pressed down flat, to print when it comes up.
    prints: Option<Print>,
    pressed: Option<Pressed>,
    /// How far it's slid since it came down, m.
    slid: f32,
    /// Where its streak has got to, and how long that is so far, m.
    last: Option<Vec3>,
    along: f32,
    /// Seconds since it touched anything.
    clear: f32,
    seed: f32,
}

/// A foot or a hand down on something: its middle there, the way that faces, the way its toes or fingers point along it, and
/// how flat it lay, 0 to 1.
struct Pressed {
    at: Vec3,
    out: Vec3,
    toes: Vec3,
    flat: f32,
}

/// Which foot or hand a body is, if it's one.
fn print_of(ctx: &Context, body: BodyHandle) -> Option<Print> {
    let id = ObjectId::from_bits(ctx.world.body(body)?.user_data);
    ctx.objects.get(id).filter(|o| o.bleeds)?;
    ctx.humans.iter().find_map(|h| {
        let segment = h.flesh.pieces.iter().find(|p| p.object == id)?.segment;
        let shod = || h.flesh.clothes.iter().any(|w| w.garment.covers.contains(&segment));
        match segment {
            6 | 12 => Some(if shod() { Print::Shoe } else { Print::Foot }),
            9 | 15 => Some(Print::Hand),
            _ => None,
        }
    })
}

fn pick_up(ctx: &Context, body: BodyHandle, at: Vec3, blood: f32) -> Option<Carried> {
    let half = match &ctx.world.body(body)?.shape {
        Shape::Hull(hull) => (hull.max - hull.min) * 0.5,
        Shape::Sphere { radius } => Vec3::splat(radius * 0.4),
        Shape::Plane => return None,
    };
    let mut sides = half.to_array();
    sides.sort_by(f32::total_cmp);
    Some(Carried {
        body,
        blood,
        most: 4.0 * sides[1] * sides[2] * TOUCHES * CLINGS,
        wide: (2.0 * sides[1] * 0.8).min(0.34),
        prints: print_of(ctx, body),
        pressed: None,
        slid: 0.0,
        last: None,
        along: 0.0,
        clear: 0.0,
        seed: (at.x * 371.0 + at.z * 173.0).rem_euclid(97.0),
    })
}

pub(crate) fn step(ctx: &mut Context, dt: f32) {
    let mut carried = std::mem::take(&mut ctx.carried);
    if carried.is_empty() && !ctx.gore.any_wet() {
        ctx.carried = carried;
        return;
    }
    carried.iter_mut().for_each(|c| c.clear += dt);
    let still = |b: BodyHandle| ctx.world.body(b).is_none_or(|b| !b.is_dynamic());
    // something moving on something that isn't, and which way out of that it lies
    let touches: Vec<(BodyHandle, Vec3, Vec3)> = ctx
        .world
        .touches()
        .filter_map(|(a, b, at, normal)| match (still(a), still(b)) {
            (false, true) => Some((a, at, -normal)),
            (true, false) => Some((b, at, normal)),
            _ => None,
        })
        .collect();
    for (body, at, out) in touches {
        let known = carried.iter().position(|c| c.body == body);
        let most = known.map_or(2e-6, |i| carried[i].most - carried[i].blood);
        let taken = ctx.gore.take_up(at, most.max(0.0));
        let i = match (known, taken) {
            (Some(i), _) => i,
            (None, Some(blood)) if blood > 0.0 => {
                let Some(new) = pick_up(ctx, body, at, blood) else { continue };
                carried.push(new);
                carried.len() - 1
            }
            _ => continue,
        };
        let c = &mut carried[i];
        c.clear = 0.0;
        let b = ctx.world.body(body).unwrap();
        if known.is_some() {
            c.blood += taken.unwrap_or(0.0);
        }
        let moving = b.velocity_at(at);
        let speed = (moving - out * moving.dot(out)).length();
        c.slid += speed * dt;
        if let Some(print) = c.prints.filter(|&p| c.slid < SLIDES[(p != Print::Hand) as usize]) {
            let toes = b.rotation * if print == Print::Hand { Vec3::NEG_Y } else { Vec3::Z };
            let lies = toes - out * toes.dot(out);
            let flat = lies.length();
            let Shape::Hull(hull) = &b.shape else { continue };
            // as it was when it lay flattest, between the heel coming down and the toes going up
            if speed < PRESSED && flat > c.pressed.as_ref().map_or(0.85, |p| p.flat) {
                let middle = b.to_world((hull.min + hull.max) * 0.5);
                c.pressed = Some(Pressed { at: middle - out * (middle - at).dot(out), out, toes: lies / flat, flat });
            }
            c.last = None;
            continue;
        }
        // in a pool it leaves nothing that shows, and its streak starts from the edge
        let Some(last) = c.last.filter(|l| taken.is_none() && l.distance(at) < 0.4 && (*l - at).dot(out).abs() < 0.02) else {
            c.last = Some(at);
            continue;
        };
        let went = at - last;
        let far = went.length();
        if far < LENGTH || c.blood < 0.01 * c.most {
            continue;
        }
        // what it lays thins as it runs out
        let film = 0.6 * CLINGS * (c.blood / c.most).powf(0.8);
        c.along += far;
        ctx.gore.streak(at, out, went / far, far, c.wide, film, c.along, c.seed);
        c.blood = (c.blood - film * c.wide * far * 0.5).max(0.0);
        c.last = Some(at);
        c.pressed = None;
    }
    // up again
    for c in carried.iter_mut().filter(|c| c.clear > 0.04) {
        (c.last, c.slid) = (None, 0.0);
        let (Some(Pressed { at, out, toes, .. }), Some(print)) = (c.pressed.take(), c.prints) else { continue };
        let Some(b) = ctx.world.body(c.body) else { continue };
        let left = (b.rotation * Vec3::X).dot(toes.cross(out)) > 0.0;
        let Shape::Hull(hull) = &b.shape else { continue };
        let reach = hull.max - hull.min;
        let long = if print == Print::Hand { reach.y } else { reach.z };
        let film = CLINGS * (c.blood / c.most).min(1.0);
        ctx.gore.print(print, Mat3::from_cols(toes, out, toes.cross(out)), at, long, left, film, c.seed);
        c.blood *= 1.0 - PRINTED;
    }
    // too little to see, or so long since that it's dried on
    carried.retain(|c| c.blood > 0.004 * c.most && c.clear < 60.0 && ctx.world.body(c.body).is_some());
    ctx.carried = carried;
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::gore::{Bleed, Form};
    use glengine_physics::Body;
    use glengine_render::Material;

    /// A floor with a pool of blood at the origin, and what `f` does on it.
    fn by_a_pool(f: impl FnOnce(&mut Context)) {
        crate::context::tests::with_test_context(|ctx| {
            ctx.spawn(Body::new_static(Shape::cuboid(Vec3::new(5.0, 0.1, 5.0))).with_position(Vec3::NEG_Y * 0.1), Material::CONCRETE);
            let tap = ctx.world.add_body(Body::new_static(Shape::sphere(0.005)).with_position(Vec3::Y * 0.15));
            ctx.gore.attach_body_bleeder(tap, Vec3::ZERO, Vec3::NEG_Y, Bleed::pour(60.0, 0.3, 3.0, 70.0));
            for _ in 0..240 {
                ctx.gore.update(&ctx.world, &ctx.objects, 1.0 / 60.0);
            }
            ctx.world.remove_body(tap);
            f(ctx);
        });
    }

    fn streaks(ctx: &Context) -> Vec<(Vec3, f32)> {
        ctx.gore.splats().filter_map(|s| if let Form::Streak { film, .. } = s.form { Some((s.transform.w_axis.truncate(), film)) } else { None }).collect()
    }

    #[test]
    fn a_box_slid_out_of_a_pool_leaves_a_streak_that_runs_out() {
        by_a_pool(|ctx| {
            let id = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::new(0.05, 0.03, 0.05)), 800.0).with_position(Vec3::new(0.0, 0.03, 0.0)), Material::CONCRETE);
            let body = ctx.objects.get(id).unwrap().body.unwrap();
            for step in 0..240 {
                if step > 20 {
                    let body = ctx.world.body_mut(body).unwrap();
                    body.wake();
                    body.linear_velocity.x = 0.8;
                }
                ctx.step_physics(1.0 / 60.0);
            }
            let streaks = streaks(ctx);
            assert!(streaks.len() > 5, "{} lengths of streak", streaks.len());
            assert!(streaks.iter().all(|(at, _)| at.x > 0.02 && at.z.abs() < 0.06), "{streaks:?}");
            assert!(streaks[0].1 > 2.0 * streaks.last().unwrap().1, "it doesn't thin: {streaks:?}");
        });
    }

    #[test]
    fn a_box_on_a_clean_floor_leaves_nothing() {
        by_a_pool(|ctx| {
            let id = ctx.spawn(Body::new_dynamic(Shape::cuboid(Vec3::splat(0.05)), 800.0).with_position(Vec3::new(1.0, 0.05, 0.0)), Material::CONCRETE);
            let body = ctx.objects.get(id).unwrap().body.unwrap();
            for _ in 0..90 {
                let body = ctx.world.body_mut(body).unwrap();
                body.wake();
                body.linear_velocity.x = 0.8;
                ctx.step_physics(1.0 / 60.0);
            }
            assert!(streaks(ctx).is_empty() && ctx.carried.is_empty());
        });
    }

    #[test]
    fn someone_who_walks_through_blood_prints_it_fainter_at_each_step() {
        by_a_pool(|ctx| {
            let person = crate::human::spawn_human(ctx, Vec3::new(-0.09, 0.01, -1.6), 0.0, 1.75, 75.0);
            ctx.humans[person].walk(Some(Vec3::Z * 1.2));
            for _ in 0..360 {
                ctx.step_physics(1.0 / 60.0);
            }
            let prints: Vec<f32> = ctx.gore.splats().filter_map(|s| if let Form::Print { film, .. } = s.form { Some(film) } else { None }).collect();
            assert!(prints.len() >= 2, "{} prints", prints.len());
            assert!(prints.windows(2).all(|p| p[1] <= p[0] * 1.01), "{prints:?}");
        });
    }
}
