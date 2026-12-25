//! Looking into someone: where every part of them is right now and what's been done to it, for showing.

use crate::anatomy::{Kind, SEGMENTS};
use crate::carve::Shape;
use crate::context::Context;
use crate::human;
use crate::injury::Harm;
use glam::{Mat4, Vec2, Vec3};
use glengine_render::Form;

/// One bone, organ, vessel or nerve, or a stretch of it, as a line with a thickness, m in the world.
#[derive(Clone, Copy, Debug)]
pub struct Inside {
    /// Which of `structures` it's part of.
    pub structure: usize,
    pub kind: Kind,
    pub from: Vec3,
    pub to: Vec3,
    pub thick: f32,
    /// The worst that's happened to it.
    pub harm: Option<Harm>,
    /// Whether it's broken off at `to`: the rest carries on from there, wherever its piece has gone.
    pub broken_off: bool,
}

/// How bad a harm is next to others, for telling which to show.
pub fn gravity(harm: Harm) -> f32 {
    match harm {
        Harm::Bruised => 0.15,
        Harm::Concussed => 0.4,
        Harm::Dislocated | Harm::Broken | Harm::Burned => 0.6,
        Harm::Cut | Harm::Shot | Harm::Ruptured | Harm::Blasted => 0.75,
        Harm::TornApart | Harm::Crushed => 1.0,
    }
}

impl Context {
    /// Everything inside someone where it is now, on whichever piece of them it's gone with.
    pub fn see_inside(&self, human: usize) -> Vec<Inside> {
        let flesh = &self.humans[human].flesh;
        let transforms: Vec<Option<Mat4>> =
            flesh.pieces.iter().map(|p| self.objects.get(p.object).and_then(|o| o.body).and_then(|b| self.world.body(b)).map(|b| b.transform())).collect();
        let placed = flesh.placements(&transforms);
        self.insides(human, |p| flesh.piece_holding(p).and_then(|k| placed[k]))
    }

    /// Everything that's come off someone, biggest first: what it is and its mass, kg. What's still joined together,
    /// an arm and its hand, is one thing.
    pub fn came_off(&self, human: usize) -> Vec<(String, f32)> {
        let person = &self.humans[human];
        let flesh = &person.flesh;
        let body = |k: usize| self.objects.get(flesh.pieces[k].object).and_then(|o| o.body).filter(|&b| self.world.body(b).is_some());
        let Some(trunk) = flesh.piece_holding(human::HEART).and_then(body) else { return Vec::new() };
        let mut counted = human::joined_to(self, human, trunk);
        let mut off = Vec::new();
        for k in 0..flesh.pieces.len() {
            let Some(b) = body(k).filter(|b| !counted.contains(b)) else { continue };
            let with = human::joined_to(self, human, b);
            let mut pieces: Vec<(f32, usize)> = (0..flesh.pieces.len()).filter_map(|k| Some((self.world.body(body(k).filter(|b| with.contains(b))?)?.mass(), k))).collect();
            pieces.sort_by(|a, b| b.0.total_cmp(&a.0));
            let name = match flesh.finger(pieces[0].1) {
                Some(finger) => finger,
                None if pieces[0].0 < 0.35 => format!("a piece of the {}", SEGMENTS[flesh.pieces[pieces[0].1].segment]),
                None => SEGMENTS[flesh.pieces[pieces[0].1].segment].to_string(),
            };
            let mass = pieces.iter().map(|p| p.0).sum();
            off.push((if pieces.len() > 1 { format!("{name} and what's on it") } else { name }, mass));
            counted.extend(with);
        }
        off.sort_by(|a: &(String, f32), b| b.1.total_cmp(&a.1));
        off
    }

    /// The same as they'd be stood up whole in the template's frame: feet at the origin, facing +Z.
    pub fn atlas(&self, human: usize) -> Vec<Inside> {
        self.insides(human, |_| Some(Mat4::IDENTITY))
    }

    /// The blade planes that are still visible in someone, in their current pose.
    pub fn cuts(&self, human: usize) -> Vec<[Vec3; 4]> {
        let flesh = &self.humans[human].flesh;
        flesh
            .carves
            .iter()
            .filter_map(|carve| {
                let Shape::Gash { quad, .. } = &carve.shape else { return None };
                let placed: Vec<Vec3> = quad.iter().map(|&p| crate::carve::place(self, human, p, carve.segment)).collect::<Option<_>>()?;
                placed.try_into().ok()
            })
            .collect()
    }

    fn insides(&self, human: usize, place: impl Fn(Vec3) -> Option<Mat4>) -> Vec<Inside> {
        let person = &self.humans[human];
        let t = &person.flesh.template;
        let mut worst: Vec<Option<Harm>> = vec![None; t.insides.structures.len()];
        for injury in &person.injuries {
            let was = &mut worst[injury.structure];
            if was.is_none_or(|w| gravity(w) < gravity(injury.harm)) {
                *was = Some(injury.harm);
            }
        }
        let mut seen = Vec::new();
        for ((form, _), &structure) in t.insides.anatomy.parts.iter().zip(&t.insides.owners) {
            let (from, to, thick) = match *form {
                Form::Cone { a, b, ra, rb } => (a, b, ra + rb),
                Form::Ellipsoid { center, radii, rotation } => {
                    // drawn down its longest axis, as thick as the other two
                    let long = (0..3).max_by(|&i, &j| radii[i].total_cmp(&radii[j])).unwrap_or(0);
                    let thick = (radii.element_sum() - radii[long]) * 0.5;
                    let reach = rotation * Vec3::AXES[long] * (radii[long] - thick).max(0.0);
                    (center - reach, center + reach, thick * 2.0)
                }
            };
            // something hurt may be in pieces now: each stretch of it goes where the piece holding it went,
            // split where the piece changes, found to within a 256th of its length
            let mut ends = vec![0.0];
            if worst[structure].is_some() {
                const SAMPLES: usize = 8;
                let on = |t: f32| place(from.lerp(to, t));
                let mut was = on(0.0);
                for i in 1..=SAMPLES {
                    let (mut lo, mut hi) = ((i - 1) as f32 / SAMPLES as f32, i as f32 / SAMPLES as f32);
                    let now = on(hi);
                    if now == was {
                        continue;
                    }
                    for _ in 0..5 {
                        let mid = (lo + hi) * 0.5;
                        if on(mid) == was {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    ends.push((lo + hi) * 0.5);
                    was = now;
                }
            }
            ends.push(1.0);
            for (i, pair) in ends.windows(2).enumerate() {
                let (a, b) = (from.lerp(to, pair[0]), from.lerp(to, pair[1]));
                let Some(place) = place((a + b) * 0.5) else { continue };
                seen.push(Inside {
                    structure,
                    kind: t.insides.structures[structure].kind,
                    from: place.transform_point3(a),
                    to: place.transform_point3(b),
                    thick: thick * place.x_axis.truncate().length(),
                    harm: worst[structure],
                    broken_off: i + 2 < ends.len(),
                });
            }
        }
        seen
    }

    /// Where a point of someone's standing template frame is now, on whichever piece of them holds it.
    pub fn on_body(&self, human: usize, segment: usize, rest: Vec3) -> Option<Vec3> {
        (human < self.humans.len()).then(|| crate::carve::place(self, human, rest, segment)).flatten()
    }

    /// Where a point of the world is in the window, px from the top left, and how many px a meter is there;
    /// nothing if it's behind the camera.
    pub fn project(&self, at: Vec3) -> Option<(Vec2, f32)> {
        let size = self.window().inner_size();
        let (wide, high) = (size.width.max(1) as f32, size.height.max(1) as f32);
        let clip = self.camera.projection(wide / high) * self.camera.view() * at.extend(1.0);
        (clip.w > 0.05).then(|| {
            let flat = Vec2::new(clip.x, -clip.y) / clip.w * 0.5 + 0.5;
            (flat * Vec2::new(wide, high), high * 0.5 / ((self.camera.fov_y * 0.5).tan() * clip.w))
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::flesh;
    use crate::human::spawn_human;
    use glam::Vec3;
    use glengine_physics::{Body, Shape};
    use glengine_render::Material;

    #[cfg(windows)]
    #[test]
    fn a_broken_shin_shows_in_two_where_it_broke() {
        crate::context::tests::with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = spawn_human(ctx, Vec3::ZERO, 0.0, 1.75, 75.0);
            let dt = 1.0 / 60.0;
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let tibia = ctx.humans[h].structure_named("left tibia");
            assert_eq!(ctx.see_inside(h).iter().filter(|p| p.structure == tibia).count(), ctx.atlas(h).iter().filter(|p| p.structure == tibia).count());
            flesh::break_at(ctx, h, 5, Vec3::new(0.09, 0.3, 0.02), Vec3::NEG_Z, 1.2);
            for _ in 0..30 {
                ctx.time += dt;
                ctx.step_physics(dt);
            }
            let shown = ctx.see_inside(h);
            let stretches: Vec<_> = shown.iter().filter(|p| p.structure == tibia).collect();
            let breaks: Vec<_> = stretches.iter().filter(|p| p.broken_off).collect();
            assert!(!breaks.is_empty() && stretches.len() > ctx.atlas(h).iter().filter(|p| p.structure == tibia).count(), "{} stretches", stretches.len());
            // the break is where it was struck, a third of the way up the shin give or take
            let flesh = &ctx.humans[h].flesh;
            let at = breaks[0].to;
            let feet = ctx.world.body(ctx.objects.get(flesh.pieces[flesh.piece_holding(Vec3::new(0.09, 0.05, 0.0)).unwrap()].object).unwrap().body.unwrap()).unwrap().position;
            assert!(at.distance(feet) < 0.45, "break shown {:.2} m from the foot", at.distance(feet));
        });
    }
}
