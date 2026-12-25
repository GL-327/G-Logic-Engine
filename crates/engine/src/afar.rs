//! How somebody hurt or dead is drawn from further off: their own skin, wounds, hair and clothes as they are, thinned from
//! 150,000 triangles to a few thousand. The unhurt have figures to be drawn as (see `figure`), but nobody else is cut open the
//! way they are, so theirs is made from what's drawn of them close to, in the workshop, once they've been let be for a moment.
//! Blood on them is kept by where it is on the standing body and not by corners (see `film`), so it's as it was to a millimeter.

use crate::figure::hung;
use crate::flesh::Flesh;
use crate::thin::thin;
use crate::workshop::{later, Later};
use glam::{Mat4, Vec3};
use glengine_render::{MadeMesh, MeshData, MeshId, MeshMaker, Renderer, Surface, Vertex};

/// How many triangles each comes to and how near it's good to, m, through the game's ordinary view (see `figure::VIEW`). The
/// first has three times a figure's at that distance: there's more to see of somebody cut open.
const TRIANGLES: [usize; 2] = [16_000, 4_000];
const GOOD_FROM: [f32; 2] = [6.0, 15.0];
/// How much nearer than that they have to come to be drawn whole again, or somebody walking along there would see them change
/// over and over.
const LETS_GO: f32 = 0.94;
/// How long nothing new has to have been done to them for one to be begun, s, and how long one does for with blood landing on them:
/// what soaks into clothes and dries on skin is shown by corners, if what runs down them isn't.
const LET_BE: f32 = 0.8;
const STAINS_WAIT: f32 = 4.0;

type Joined = Vec<(usize, usize)>;

/// Somebody as they're drawn from further off, for as long as nothing's changed on them.
#[derive(Default)]
pub(crate) struct Afar {
    made: Option<([MeshId; 2], Mark)>,
    making: Option<(Later<[MadeMesh; 2]>, Mark)>,
    /// How often blood on them had been shown when the last was begun, and how long ago that is, s.
    stains: u32,
    since: f32,
    /// How long they've been as they are, s, and what of.
    still: f32,
    of: Mark,
    /// Which one they were last drawn as.
    level: Option<usize>,
}

/// What it goes by whether they've changed: how often they've been opened, and what's joined to what.
#[derive(Clone, Default, PartialEq)]
struct Mark {
    opened: u32,
    joined: Joined,
}

impl Afar {
    /// Which mesh to draw them as from `away`, m, if they're far enough off and there's one of them as they are now. Has one made when
    /// they've been let be long enough for it to be worth it.
    pub(crate) fn mesh(&mut self, flesh: &Flesh, joined: &Joined, bones: &[Mat4], (away, dt): (f32, f32), renderer: &mut Renderer, wait: bool) -> Option<MeshId> {
        let now = Mark { opened: flesh.opened, joined: joined.clone() };
        self.still = if self.of == now && !flesh.is_being_opened() { self.still + dt } else { 0.0 };
        self.of = now;
        self.since += dt;
        if let Some((making, of)) = self.making.take() {
            if wait {
                making.wait();
            }
            match making.take() {
                Ok(made) => {
                    self.forget(renderer);
                    self.made = Some((made.map(|mesh| renderer.place_mesh(mesh)), of));
                }
                Err(making) => self.making = Some((making, of)),
            }
        }
        let far = |k: usize| away > GOOD_FROM[k] * if self.level.is_some_and(|last| last >= k) { LETS_GO } else { 1.0 };
        let level = far(0).then(|| far(1) as usize);
        let fits = self.made.as_ref().is_some_and(|(_, of)| *of == self.of);
        let stale = self.stains != flesh.restains && self.since > STAINS_WAIT;
        if level.is_some() && (!fits || stale) && self.making.is_none() && self.still > LET_BE {
            (self.stains, self.since) = (flesh.restains, 0.0);
            self.making = Some((make(flesh, joined.clone(), bones.to_vec(), renderer.maker()), self.of.clone()));
        }
        self.level = level.filter(|_| fits);
        self.level.and_then(|level| Some(self.made.as_ref()?.0[level]))
    }

    /// The meshes there are of them.
    pub(crate) fn meshes(&self) -> impl Iterator<Item = MeshId> + '_ {
        self.made.iter().flat_map(|made| made.0)
    }

    /// Gives back what the card has of them.
    pub(crate) fn forget(&mut self, renderer: &mut Renderer) {
        if let Some((meshes, _)) = self.made.take() {
            meshes.into_iter().for_each(|mesh| renderer.remove_mesh(mesh));
        }
    }
}

fn make(flesh: &Flesh, joined: Joined, bones: Vec<Mat4>, maker: MeshMaker) -> Later<[MadeMesh; 2]> {
    let mut body = flesh.shared();
    later(false, move || {
        let group = body.groups(&joined);
        let mut whole = body.mesh_shown(&joined).0;
        whole.append(&body.walls_mesh(&joined));
        for worn in body.clothes.iter_mut().filter(|worn| worn.object.is_some()) {
            whole.append(&worn.hang_still(&group));
        }
        thinned(&whole, &bones).map(|mesh| maker.make(&mesh))
    })
}

/// `whole` at each number of triangles, as near as can be to its shape stood up and as `bones` have it now.
fn thinned(whole: &MeshData, bones: &[Mat4]) -> [MeshData; 2] {
    /// How much more a wound's edge counts than as much of anything else.
    const WOUND: f32 = 3.0;
    let hair = |i: u32| whole.vertices[i as usize].surface == Surface::Hair as u32;
    let triangles: Vec<[u32; 3]> = whole.indices.as_chunks().0.to_vec();
    let (strands, rest): (Vec<[u32; 3]>, Vec<[u32; 3]>) = triangles.into_iter().partition(|t| hair(t[0]));
    let shapes = [whole.vertices.iter().map(|v| Vec3::from(v.position)).collect(), whole.vertices.iter().map(|v| hung(v, bones)).collect()];
    let worth: Vec<f32> = whole.vertices.iter().map(|v| if v.surface == Surface::Flesh as u32 || v.surface == Surface::Bone as u32 { WOUND } else { 1.0 }).collect();
    let tufts = tufts(&strands);
    let mut levels = thin(&shapes, &worth, &rest, &TRIANGLES).into_iter().zip([4, 14]).map(|(triangles, every)| {
        let mut mesh = crate::figure::compact(&whole.vertices, &triangles);
        for tuft in tufts.iter().step_by(every) {
            wider(whole, tuft, (every as f32).sqrt(), &mut mesh);
        }
        mesh
    });
    std::array::from_fn(|_| levels.next().unwrap_or_default())
}

/// The tufts of hair `triangles` make, each one's own: they come one after another and share no corner.
fn tufts(triangles: &[[u32; 3]]) -> Vec<&[[u32; 3]]> {
    let mut last = 0;
    triangles.chunk_by(|a, b| {
        last = last.max(*a.iter().max().unwrap());
        *b.iter().min().unwrap() <= last
    }).collect()
}

/// A tuft that stands for the others round it, `by` times as wide as it was: its corners go in pairs, one on either side, to its tip.
fn wider(whole: &MeshData, tuft: &[[u32; 3]], by: f32, mesh: &mut MeshData) {
    let (Some(first), Some(last)) = (tuft.iter().flatten().min(), tuft.iter().flatten().max()) else { return };
    let corners = &whole.vertices[*first as usize..=*last as usize];
    let base = mesh.vertices.len() as u32;
    mesh.vertices.extend(corners.iter().enumerate().map(|(i, v)| {
        let at = Vec3::from(v.position);
        let to = corners.get(i ^ 1).map_or(at, |other| at + (at - Vec3::from(other.position)) * 0.5 * (by - 1.0));
        Vertex { position: to.to_array(), ..*v }
    }));
    mesh.indices.extend(tuft.iter().flatten().map(|i| i - first + base));
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::cloth::{SHIRT, SHOES, TROUSERS};
    use crate::context::tests::with_test_context;
    use crate::{spawn_person, Build, Person};
    use glengine_physics::{Body, Shape};
    use glengine_render::Material;

    /// Cut open and lying there, they're few triangles from afar, all of them where the whole of them is, wounds and all.
    #[test]
    fn someone_hurt_is_few_triangles_from_afar_and_the_same_shape() {
        with_test_context(|ctx| {
            ctx.clear();
            ctx.spawn(Body::new_static(Shape::Plane), Material::CONCRETE);
            let h = spawn_person(ctx, Vec3::ZERO, 0.0, &Person { clothes: vec![TROUSERS, SHIRT, SHOES], ..Person::new(Build::WOMAN, 1.68, 9) });
            let belly = |z: f32| [Vec3::new(-0.35, 1.12, z), Vec3::new(0.35, 1.06, z)];
            ctx.chop(belly(0.5), belly(0.03), 260.0, 400.0);
            for _ in 0..30 {
                ctx.time += 1.0 / 60.0;
                ctx.step_physics(1.0 / 60.0);
            }
            let flesh = &mut ctx.humans[h].flesh;
            flesh.draw_walls(true);
            let joined: Joined = crate::human::whole_joints();
            let bones = vec![Mat4::IDENTITY; flesh.pieces.len() + crate::figure::BONES];
            let mut body = flesh.shared();
            let mut whole = body.mesh_shown(&joined).0;
            let skin = whole.indices.len() / 3;
            whole.append(&body.walls_mesh(&joined));
            let walls = whole.indices.len() / 3 - skin;
            let group = body.groups(&joined);
            for worn in body.clothes.iter_mut().filter(|worn| worn.object.is_some()) {
                whole.append(&worn.hang_still(&group));
            }
            let begun = std::time::Instant::now();
            let made = thinned(&whole, &bones);
            let hair = |mesh: &MeshData| mesh.indices.chunks(3).filter(|t| mesh.vertices[t[0] as usize].surface == Surface::Hair as u32).count();
            println!("{} triangles, {skin} of skin and {walls} of walls, {} of hair: {:?} from afar, {:?} of hair, in {:.2} s", whole.indices.len() / 3, hair(&whole), made.each_ref().map(|m| m.indices.len() / 3), made.each_ref().map(hair), begun.elapsed().as_secs_f32());
            assert!(walls > 100, "they weren't opened");
            let bounds = |mesh: &MeshData| mesh.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
            let (low, high) = bounds(&whole);
            for (mesh, most) in made.iter().zip(TRIANGLES) {
                let flesh = |mesh: &MeshData| mesh.vertices.iter().filter(|v| v.surface == Surface::Flesh as u32).count();
                assert!(mesh.indices.len() / 3 - hair(mesh) <= most && flesh(mesh) > 10, "{} triangles, {} corners of flesh", mesh.indices.len() / 3, flesh(mesh));
                let (at_low, at_high) = bounds(mesh);
                assert!(at_low.distance(low) < 0.03 && at_high.distance(high) < 0.03, "from {at_low} to {at_high}, where they go from {low} to {high}");
            }
        });
    }
}
