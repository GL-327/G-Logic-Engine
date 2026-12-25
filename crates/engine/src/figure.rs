//! How people are drawn from further off than their own skin is worth: a few thousand triangles from across a room and a
//! few hundred from across a car park, where a person's own skin, hair and clothes are 150,000. Everyone of a build in the
//! same cut of clothes has the same meshes, hung from bones and dyed in colors of their own (see `DrawItem::hangs`).

use crate::anatomy;
use crate::build::{Build, Sex};
use crate::cloth::{Cut, Fit, Garment};
use crate::drape;
use crate::face::{self, Features, Looks};
use crate::flesh::{self, Template};
use crate::gait::Skeleton;
use crate::hair::{Hat, Style};
use crate::hand::Hands;
use crate::human::{ELBOW, HIP, JOINT_COUNT, KNEE, LEFT, NECK, RIGHT, SHOULDER};
use crate::landmarks::Landmarks;
use crate::meshing::noise;
use crate::thin::thin;
use crate::workshop::{later, Later};
use glam::{Mat4, Quat, Vec3, Vec4};
use glengine_physics::HashMap;
use glengine_render::{Material, MeshData, MeshId, Renderer, Surface, Vertex, TINTS};
use rayon::prelude::*;
use std::sync::{Arc, Mutex, OnceLock};

/// How many meshes a figure has, finest first, how many triangles each comes to, and how far off each is good to, m, as
/// seen through the game's ordinary view, half of whose height is this wide at a meter.
pub(crate) const LEVELS: usize = 3;
const TRIANGLES: [usize; LEVELS] = [5200, 1500, 420];
const GOOD_TO: [f32; LEVELS - 1] = [8.0, 20.0];
pub(crate) const VIEW: f32 = 0.7;

/// A person's bones: the body's pieces, the eyes and lids, and the fingers (see `Flesh::bones`).
pub(crate) const BONES: usize = 16 + face::BONES + crate::hand::BONES;
/// The most garments a figure can be dyed: two of its eight tints are its skin and hair, and a hat has the last.
pub(crate) const MOST_WORN: usize = 6;
const SKIN: u32 = 0;
const HAIR: u32 = 1;
const WORN: u32 = 2;
const HAT: u32 = 7;
/// How many of its triangles are its head's: eyes, ears, hair and what's worn on it.
const HEADS: [usize; LEVELS] = [1960, 350, 70];

/// What tells one figure's meshes from another's: the build and each garment's cut, fit and thickness, and then the head's.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Kind {
    body: Dressed,
    head: Head,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Dressed {
    build: Build,
    worn: Vec<(Cut, Fit, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Head {
    hair: Style,
    beard: bool,
    hat: Option<Hat>,
    glasses: bool,
}

impl Head {
    fn looks(self) -> Looks {
        let mut looks = Looks::plain(self.hair).wearing(self.hat.map(|hat| (hat, Vec3::ONE)), self.glasses);
        looks.beard = self.beard;
        looks
    }
}

/// Everyone's meshes, by kind.
#[derive(Default)]
pub(crate) struct Figures(HashMap<Kind, Meshes>);

enum Meshes {
    Making(Later<[MeshData; LEVELS]>),
    Made([MeshId; LEVELS]),
}

/// How one person is drawn as a figure.
#[derive(Clone)]
pub(crate) struct Figure {
    kind: Kind,
    garments: Vec<Garment>,
    pub(crate) tints: [Vec4; 4 * TINTS],
}

impl Figure {
    pub(crate) fn new(build: Build, garments: &[Garment], looks: &Looks) -> Figure {
        let most = MOST_WORN - looks.hat.is_some() as usize;
        // what's under everything else is what's left off
        let garments: Vec<Garment> = garments.iter().copied().skip(garments.len().saturating_sub(most)).collect();
        let mut tints = [Vec4::ONE; 4 * TINTS];
        tints[SKIN as usize] = looks.skin.extend(1.0);
        tints[HAIR as usize] = looks.hair.extend(1.0);
        for (tint, garment) in tints[WORN as usize..].iter_mut().zip(&garments) {
            *tint = looks.dyed(garment.fabric).color.extend(1.0);
        }
        // whoever they're drawn as till their own's made may have more on: that's all the color of what's over the rest
        if let Some(outer) = garments.len().checked_sub(1) {
            let color = tints[WORN as usize + outer];
            tints[WORN as usize + outer..=HAT as usize].fill(color);
        }
        if let Some((_, color)) = looks.hat {
            tints[HAT as usize] = color.extend(1.0);
        }
        let worn = garments.iter().map(|g| (g.cut, g.fit, g.fabric.thickness.to_bits())).collect();
        let head = Head { hair: looks.style, beard: looks.beard, hat: looks.hat.map(|(hat, _)| hat), glasses: looks.glasses };
        Figure { kind: Kind { body: Dressed { build, worn }, head }, garments, tints }
    }
}

impl Figure {
    pub(crate) fn sex(&self) -> Sex {
        self.kind.body.build.sex
    }
}

/// Which of a figure's meshes does for someone who looks `away` m off, who was last drawn with `last`: they've to be a
/// little past where it changes for it to, or someone walking along there would flicker.
pub(crate) fn level(away: f32, last: Option<usize>) -> usize {
    GOOD_TO.iter().enumerate().position(|(k, &to)| away < if last.is_some_and(|last| last <= k) { to * 1.06 } else { to }).unwrap_or(LEVELS - 1)
}

impl Figures {
    /// The mesh of `figure` at `level`, or that of someone much like them while it's being made. With `wait`, it's made
    /// before anything goes on.
    pub(crate) fn mesh(&mut self, renderer: &mut Renderer, figure: &Figure, level: usize, wait: bool) -> Option<MeshId> {
        if let Some(Meshes::Made(meshes)) = self.0.get(&figure.kind) {
            return Some(meshes[level]);
        }
        // whoever's the first of their sex is wanted now: till there's one of them nobody else can be drawn as them either
        let first = !self.0.keys().any(|kind| kind.body.build.sex == figure.kind.body.build.sex);
        let making = self.0.entry(figure.kind.clone()).or_insert_with(|| {
            let (kind, garments) = (figure.kind.clone(), figure.garments.clone());
            Meshes::Making(later(first, move || make(&Template::of(&kind.body.build), &garments, kind)))
        });
        let Meshes::Making(later) = making else { return None };
        if wait {
            later.wait();
        }
        if let Some(made) = later.get() {
            let meshes = made.each_ref().map(|mesh| renderer.create_scenery(mesh));
            *making = Meshes::Made(meshes);
            return Some(meshes[level]);
        }
        let (body, head) = (&figure.kind.body, figure.kind.head);
        let like = |kind: &Kind| (kind.body.build.sex == body.build.sex) as u32 * 4 + (kind.body.build == body.build) as u32 * 2 + (kind.head.hair == head.hair) as u32;
        self.0.iter().filter_map(|(kind, meshes)| if let Meshes::Made(meshes) = meshes { Some((like(kind), meshes[level])) } else { None }).max_by_key(|m| m.0).filter(|m| m.0 >= 4).map(|m| m.1)
    }

    /// Makes these on the game's own threads, and waits for them.
    pub(crate) fn make_now(&mut self, renderer: &mut Renderer, figures: &[Figure]) {
        let made: Vec<_> = figures.par_iter().map(|figure| make(&Template::of(&figure.kind.body.build), &figure.garments, figure.kind.clone())).collect();
        for (figure, meshes) in figures.iter().zip(made) {
            self.0.insert(figure.kind.clone(), Meshes::Made(meshes.each_ref().map(|mesh| renderer.create_scenery(mesh))));
        }
    }

    pub(crate) fn has(&self, figure: &Figure) -> bool {
        matches!(self.0.get(&figure.kind), Some(Meshes::Made(_)))
    }

    pub(crate) fn clear(&mut self, renderer: &mut Renderer) {
        for (_, meshes) in self.0.drain() {
            if let Meshes::Made(meshes) = meshes {
                meshes.into_iter().for_each(|mesh| renderer.remove_mesh(mesh));
            }
        }
    }
}

/// Some of a figure before it's thinned: its points, how much the shape of each counts, and its triangles.
#[derive(Default)]
struct Part {
    vertices: Vec<Vertex>,
    worth: Vec<f32>,
    triangles: Vec<[u32; 3]>,
}

impl Part {
    fn add(&mut self, vertices: impl IntoIterator<Item = (Vertex, f32)>, triangles: impl IntoIterator<Item = [u32; 3]>) {
        let base = self.vertices.len() as u32;
        for (vertex, worth) in vertices {
            self.vertices.push(vertex);
            self.worth.push(worth);
        }
        self.triangles.extend(triangles.into_iter().map(|t| t.map(|i| i + base)));
    }

    /// Thinned to each of `counts` triangles.
    fn thinned(&self, counts: &[usize]) -> Vec<MeshData> {
        let shapes: Vec<Vec<Vec3>> = bent().iter().map(|bones| self.vertices.iter().map(|v| hung(v, bones)).collect()).collect();
        thin(&shapes, &self.worth, &self.triangles, counts).iter().map(|triangles| compact(&self.vertices, triangles)).collect()
    }
}

/// Only what `triangles` use of `vertices`.
pub(crate) fn compact(vertices: &[Vertex], triangles: &[[u32; 3]]) -> MeshData {
    let mut place = vec![u32::MAX; vertices.len()];
    let mut mesh = MeshData::default();
    for &i in triangles.iter().flatten() {
        if place[i as usize] == u32::MAX {
            place[i as usize] = mesh.vertices.len() as u32;
            mesh.vertices.push(vertices[i as usize]);
        }
        mesh.indices.push(place[i as usize]);
    }
    mesh
}

/// Where a point of a figure is with its bones as they are.
pub(crate) fn hung(v: &Vertex, bones: &[Mat4]) -> Vec3 {
    let at = Vec3::from(v.position);
    let [a, b, c] = v.bones.map(|b| (b & 0xffff) as usize);
    let [second, third] = v.weights;
    let mut to = bones[a].transform_point3(at) * (1.0 - second - third);
    if second > 0.0 {
        to += bones[b].transform_point3(at) * second;
    }
    if third > 0.0 {
        to += bones[c].transform_point3(at) * third;
    }
    to
}

/// The bones of the poses a figure is thinned in: stood, striding with an arm up, and sat with both hands closed on
/// something in front of them. Between them everything that bends is bent.
fn bent() -> &'static [[Mat4; BONES]; 3] {
    static BENT: OnceLock<[[Mat4; BONES]; 3]> = OnceLock::new();
    BENT.get_or_init(|| {
        let about = |angle: f32| Quat::from_rotation_x(angle);
        let limb = |hip: f32, knee: f32, shoulder: f32, elbow: f32| [(HIP, about(hip)), (KNEE, about(knee)), (SHOULDER, about(shoulder)), (ELBOW, about(elbow))];
        let posed = |left: [(usize, Quat); 4], right: [(usize, Quat); 4], neck: Quat, closed: f32| {
            let mut bends = [Quat::IDENTITY; JOINT_COUNT];
            for (side, limb) in [(LEFT, left), (RIGHT, right)] {
                limb.into_iter().for_each(|(joint, bend)| bends[side + joint] = bend);
            }
            bends[NECK] = neck;
            let mut hands = Hands::new();
            hands.step([closed; 2], 1.0);
            let skeleton = Skeleton::of(&Build::MAN);
            let body = skeleton.bones(&skeleton.placed(crate::gait::HIPS, Quat::IDENTITY, &bends, 1.0), 1.0);
            with_hands(&body, &[Mat4::IDENTITY; face::BONES], &hands)
        };
        [
            posed(limb(0.0, 0.0, 0.0, 0.0), limb(0.0, 0.0, 0.0, 0.0), Quat::IDENTITY, 0.0),
            posed(limb(-0.8, 0.5, 0.6, -0.4), limb(0.4, 1.2, -2.2, -0.8), Quat::from_rotation_y(0.7), 0.3),
            posed(limb(-1.4, 1.5, -0.9, -1.3), limb(-1.4, 1.5, -0.5, -1.7), Quat::from_rotation_x(0.4), 0.9),
        ]
    })
}

/// A body's bones with those of its eyes and fingers after them (see `Flesh::bones`).
pub(crate) fn with_hands(body: &[Mat4; 16], eyes: &[Mat4; face::BONES], hands: &Hands) -> [Mat4; BONES] {
    let turns = hands.turns();
    std::array::from_fn(|k| match k {
        0..16 => body[k],
        16..20 => body[3] * eyes[k - 16],
        _ => body[if k - 20 < crate::hand::EACH { 9 } else { 15 }] * turns[k - 20],
    })
}

/// The skin of a build thinned as far as it can be without showing at a couple of meters, which takes a quarter of a second
/// and is where every figure of that build starts from.
fn lean_skin(t: &Template) -> &'static (Vec<flesh::Vertex>, Vec<[u32; 3]>) {
    const ENOUGH: usize = 20_000;
    type Skins = Mutex<HashMap<Build, &'static OnceLock<(Vec<flesh::Vertex>, Vec<[u32; 3]>)>>>;
    static MADE: OnceLock<Skins> = OnceLock::new();
    let made = *MADE.get_or_init(Default::default).lock().unwrap().entry(t.build).or_insert_with(|| Box::leak(Box::default()));
    made.get_or_init(|| crate::workshop::apart(|| {
        let skin = t.skin(|p| Looks::plain(Style::Bald).likeness.moves(p));
        let mut whole = Part::default();
        whole.add(skin.iter().map(|v| (skin_vertex(t, v), worth(v))), t.skin_triangles().iter().copied());
        let shapes: Vec<Vec<Vec3>> = bent().iter().map(|bones| whole.vertices.iter().map(|v| hung(v, bones)).collect()).collect();
        let thinned = thin(&shapes, &whole.worth, &whole.triangles, &[ENOUGH]).remove(0);
        (skin, thinned)
    }))
}

/// Cloth thinned the same way, once for however many are wearing it: a stack of clothes is a hundred thousand triangles, and a
/// crowd's a hundred stacks.
fn lean_cloth(vertices: &[flesh::Vertex], triangles: &[[u32; 3]]) -> drape::Piece {
    const ENOUGH: usize = 3600;
    let at = |v: &flesh::Vertex| {
        let (bones, weights) = v.blend.bones(v.piece);
        Vertex::skinned(v.rest + v.off, v.rest, v.normal, Material::SKIN, bones, weights)
    };
    let shapes: Vec<Vec<Vec3>> = bent().iter().map(|bones| vertices.iter().map(|v| hung(&at(v), bones)).collect()).collect();
    let thinned = thin(&shapes, &vec![1.0; vertices.len()], triangles, &[ENOUGH]).remove(0);
    let mut place = vec![u32::MAX; vertices.len()];
    let mut used = Vec::new();
    let triangles = thinned
        .into_iter()
        .map(|t| {
            t.map(|i| {
                if place[i as usize] == u32::MAX {
                    place[i as usize] = used.len() as u32;
                    used.push(vertices[i as usize]);
                }
                place[i as usize]
            })
        })
        .collect();
    (used, triangles)
}

/// How much the shape of the skin at a point counts: a face is what's looked at, then the hands.
fn worth(v: &flesh::Vertex) -> f32 {
    match v.segment {
        3 if v.rest.z > 0.02 => 5.0,
        3 => 1.6,
        9 | 15 => 2.5,
        _ => 1.0,
    }
}

/// A point of the skin, white to be tinted.
fn skin_vertex(t: &Template, v: &flesh::Vertex) -> Vertex {
    let (bones, weights) = v.hung();
    let color = Vec3::ONE.lerp(Vec3::new(0.72, 0.56, 0.52), anatomy::pigment(&t.build, v.rest));
    Vertex::skinned(v.rest + v.off, v.rest, v.normal, Material { color, ..Material::SKIN }, bones, weights).tinted(SKIN)
}

/// Gives the skin the color of the hair where that's over it.
fn shade(mesh: &mut MeshData, looks: &Looks) {
    for v in mesh.vertices.iter_mut().filter(|v| v.surface == Surface::Skin as u32 && v.rest[1] > 1.52) {
        if looks.shaded(v.rest.into()) > 0.45 {
            v.color = [0.72; 3];
            *v = v.tinted(HAIR);
        }
    }
}

/// A figure of `kind`, which is of `t`'s build and in `garments`, put on in order.
fn make(t: &Arc<Template>, garments: &[Garment], kind: Kind) -> [MeshData; LEVELS] {
    let looks = kind.head.looks();
    let features = Features::new(t, &looks);
    let body = dressed(t, garments, kind.body);
    std::array::from_fn(|level| {
        let mut mesh = body[level].clone();
        shade(&mut mesh, &looks);
        mesh.append(&head_of(t, &looks, &features, level));
        if level > 0 {
            mesh.vertices.iter_mut().for_each(in_one_piece);
        }
        mesh
    })
}

/// Its body in its clothes, which is nearly all of the work and the same whatever's on its head: thinned the once for everybody who's
/// dressed alike.
fn dressed(t: &Arc<Template>, garments: &[Garment], kind: Dressed) -> Arc<[MeshData; LEVELS]> {
    type Bodies = Mutex<HashMap<Dressed, Arc<OnceLock<Arc<[MeshData; LEVELS]>>>>>;
    static MADE: OnceLock<Bodies> = OnceLock::new();
    let made = MADE.get_or_init(Default::default).lock().unwrap().entry(kind).or_default().clone();
    made.get_or_init(|| Arc::new(crate::workshop::apart(|| thin_body(t, garments)))).clone()
}

fn thin_body(t: &Arc<Template>, garments: &[Garment]) -> [MeshData; LEVELS] {
    /// How far in from the edges of what's worn over it something is out of sight however they move, m.
    const HIDDEN: f32 = 0.022;
    let marks = Landmarks::of(t.build);
    let mut body = Part::default();
    // one as big as these can have all its corners under a coat and its middle in the open front of it
    let shown = |triangles: &[[u32; 3]], over: &[Garment], layer: Option<u8>, points: &[flesh::Vertex]| {
        let at = |v: &flesh::Vertex| if layer.is_some() { v.rest + v.off } else { v.rest };
        let under = |segment: u32, at: Vec3| drape::under(&marks, over, layer, segment as usize, at) > HIDDEN;
        let hidden: Vec<bool> = points.iter().map(|v| under(v.segment, at(v))).collect();
        let whole = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| &points[i as usize]);
            !t.iter().all(|&i| hidden[i as usize]) || [(a, b), (b, c), (c, a)].iter().any(|(a, b)| !under(a.segment, (at(a) + at(b)) / 2.0))
        };
        triangles.iter().copied().filter(whole).collect::<Vec<_>>()
    };
    let (skin, triangles) = lean_skin(t);
    let part = compact(&skin.iter().map(|v| skin_vertex(t, v)).collect::<Vec<_>>(), &shown(triangles, garments, None, skin));
    let by_place: HashMap<[u32; 3], f32> = skin.iter().map(|v| (v.rest.to_array().map(f32::to_bits), worth(v))).collect();
    body.add(part.vertices.iter().map(|v| (*v, by_place.get(&v.rest.map(f32::to_bits)).copied().unwrap_or(1.0))), part.indices.chunks(3).map(|t| [t[0], t[1], t[2]]));
    for (k, (vertices, triangles)) in drape::worn(t, garments, lean_cloth).into_iter().enumerate() {
        let garment = garments[k];
        let cloth = |v: &flesh::Vertex| {
            let (bones, weights) = v.blend.bones(v.piece);
            Vertex::skinned(v.rest + v.off, v.rest + v.off, v.faces(v.normal), Material::new(Vec3::ONE, 0.9, 0.0, garment.cut.surface()), bones, weights).tinted(WORN + k as u32)
        };
        body.add(vertices.iter().map(|v| (cloth(v), if matches!(garment.cut, Cut::Shoes | Cut::Trainers | Cut::Boots) { 0.6 } else { 1.0 })), shown(triangles, &garments[k + 1..], Some(garment.cut.layer()), vertices));
    }
    let counts: [usize; LEVELS] = std::array::from_fn(|k| TRIANGLES[k] - HEADS[k]);
    let mut levels = body.thinned(&counts).into_iter();
    std::array::from_fn(|_| levels.next().unwrap())
}

/// Hangs a point that goes with an eye, a lid or a finger from the head or the hand instead: past the finest mesh nobody
/// can see them move, and they're given only the body's own bones (see `puppet::draw`).
fn in_one_piece(v: &mut Vertex) {
    v.bones = v.bones.map(|b| {
        let on = match b & 0xffff {
            own @ 0..16 => own,
            16..20 => 3,
            finger => if finger - 20 < crate::hand::EACH as u32 { 9 } else { 15 },
        };
        b & !0xffff | on
    });
}

/// What a head has besides its skin, at each level: eyes, ears, hair, and what's worn on it.
fn head_of(t: &Template, looks: &Looks, features: &Features, level: usize) -> MeshData {
    const HEAD: u32 = 3;
    let mut mesh = MeshData::default();
    // eyes that look about and blink from a few meters, and the dark of them from further
    match level {
        0 => {
            for eye in face::eyes_mesh(t, looks, HEAD, 16, false) {
                let base = mesh.vertices.len() as u32;
                mesh.vertices.extend(eye.vertices.into_iter().map(|v| if v.surface == Surface::Skin as u32 { v.tinted(SKIN) } else { v }));
                mesh.indices.extend(eye.indices.into_iter().map(|i| i + base));
            }
        }
        1 => {
            for side in face::EYES {
                let base = mesh.vertices.len() as u32;
                let dark = Material::new(Vec3::new(0.07, 0.055, 0.05), 0.4, 0.0, Surface::Plain);
                for (x, y) in [(-0.012, 0.0), (0.0, -0.0055), (0.012, 0.0), (0.0, 0.0055)] {
                    mesh.add_skinned_vertex(side + Vec3::new(x, y, 0.0128), side, Vec3::Z, dark, [HEAD; 3], [0.0; 2]);
                }
                mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
            }
        }
        _ => {}
    }
    let (tufts, ears) = features.tufts_and_ears();
    if looks.hat.is_some() {
        let mut part = Part::default();
        let hat = features.hat();
        // each of its panels has corners of its own, and it's only thinned if they're one another's
        let mut place: HashMap<[u32; 3], u32> = HashMap::default();
        let mut corners = Vec::new();
        let into: Vec<u32> = hat.vertices.iter().map(|v| *place.entry(v.position.map(f32::to_bits)).or_insert_with(|| { corners.push(*v); corners.len() as u32 - 1 })).collect();
        part.add(corners.iter().map(|v| (Vertex { bones: [HEAD; 3], color: [1.0; 3], ..*v }.tinted(HAT), 1.0)), hat.indices.chunks(3).map(|t| [t[0], t[1], t[2]].map(|i| into[i as usize])));
        mesh.append(&part.thinned(&[[260, 80, 36][level]])[0]);
    }
    if looks.glasses && level < 2 {
        let base = mesh.vertices.len() as u32;
        let glasses = crate::hair::glasses();
        mesh.vertices.extend(glasses.vertices.into_iter().map(|v| Vertex { bones: [HEAD; 3], ..v }));
        // only what's seen of them from in front, and from close to from over them
        mesh.indices.extend(glasses.indices.chunks(6).enumerate().filter(|(k, _)| k % 4 <= if level == 0 { 1 } else { 0 }).flat_map(|(_, side)| side.iter().map(|i| i + base)));
    }
    if level < 2 {
        for ear in ears {
            let mut part = Part::default();
            part.add(ear.vertices.iter().map(|v| (Vertex { bones: [HEAD; 3], ..*v }.tinted(SKIN), 1.0)), ear.indices.chunks(3).map(|t| [t[0], t[1], t[2]]));
            mesh.append(&part.thinned(&[[90, 16][level]])[0]);
        }
    }
    if tufts.is_empty() {
        return mesh;
    }
    // longer hair as one shape, where short hair is the color of the scalp under it; and from close enough some of the
    // tufts it's made of, wider than they are for standing for the rest
    let falls = looks.style.has_shape();
    if falls {
        let mut mass = hair_mass(t, &tufts);
        for v in &mut mass.vertices {
            *v = Vertex { bones: [HEAD; 3], ..*v }.tinted(HAIR);
        }
        let mut part = Part::default();
        part.add(mass.vertices.iter().map(|v| (*v, 1.0)), mass.indices.chunks(3).map(|t| [t[0], t[1], t[2]]));
        mesh.append(&part.thinned(&[[420, 150, 40][level]])[0]);
    }
    if level == 0 {
        const WIDER: f32 = 3.0;
        for tuft in tufts.iter().step_by(tufts.len() / if looks.hat.is_some() { 70 } else if falls { 130 } else { 460 } + 1) {
            let base = mesh.vertices.len() as u32;
            let pairs = (tuft.len() as u32 - 1) / 2;
            for (i, v) in tuft.iter().enumerate() {
                let at = Vec3::from(v.position);
                let to = if i as u32 == pairs * 2 { at } else { at + (at - Vec3::from(tuft[i ^ 1].position)) * 0.5 * (WIDER - 1.0) };
                mesh.vertices.push(Vertex { position: (to + Vec3::from(v.normal) * 0.002).to_array(), bones: [HEAD; 3], ..*v }.tinted(HAIR));
            }
            for i in 0..pairs - 1 {
                mesh.indices.extend([2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 1, 2 * i + 3, 2 * i + 2].map(|k| base + k));
            }
            mesh.indices.extend([2 * pairs - 2, 2 * pairs - 1, 2 * pairs].map(|k| base + k));
        }
    }
    mesh
}

/// All of someone's hair as one solid shape: everywhere within a few millimeters of a tuft of it, less what's inside the
/// head.
fn hair_mass(t: &Template, tufts: &[&[Vertex]]) -> MeshData {
    const CELL: f32 = 0.009;
    /// How far round each tuft counts as hair, m.
    const THICK: f32 = 0.006;
    let points: Vec<Vec3> = tufts
        .iter()
        .flat_map(|tuft| {
            let line: Vec<Vec3> = tuft.chunks(2).map(|pair| pair.iter().map(|v| Vec3::from(v.position)).sum::<Vec3>() / pair.len() as f32).collect();
            line.windows(2).flat_map(|ends| (0..4).map(|k| ends[0].lerp(ends[1], k as f32 / 4.0)).collect::<Vec<_>>()).chain(line.last().copied()).collect::<Vec<_>>()
        })
        .collect();
    let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    let (low, high) = (low - 3.0 * CELL, high + 3.0 * CELL);
    let n = ((high - low) / CELL).ceil().as_uvec3() + 1;
    let at = |x: u32, y: u32, z: u32| ((z * n.y + y) * n.x + x) as usize;
    let mut near = vec![-THICK; (n.x * n.y * n.z) as usize];
    let reach = (2.0 * THICK / CELL).ceil() as i32;
    for p in &points {
        let middle = ((*p - low) / CELL).round().as_ivec3();
        for z in -reach..=reach {
            for y in -reach..=reach {
                for x in -reach..=reach {
                    let cell = middle + glam::IVec3::new(x, y, z);
                    if cell.cmpge(glam::IVec3::ZERO).all() && cell.as_uvec3().cmplt(n).all() {
                        let off = THICK - (low + cell.as_vec3() * CELL).distance(*p);
                        let here = &mut near[at(cell.x as u32, cell.y as u32, cell.z as u32)];
                        *here = here.max(off);
                    }
                }
            }
        }
    }
    let (points, triangles) = flesh::surface_nets(
        |p| {
            let cell = ((p - low) / CELL).round().as_uvec3().min(n - 1);
            near[at(cell.x, cell.y, cell.z)]
        },
        (low, low + (n - 1).as_vec3() * CELL),
        CELL,
    );
    let outside: Vec<bool> = points.iter().map(|&p| t.quick.depth(p) < 0.001).collect();
    let triangles: Vec<[u32; 3]> = triangles.into_iter().filter(|t| t.iter().any(|&i| outside[i as usize])).collect();
    let mut normals = vec![Vec3::ZERO; points.len()];
    for t in &triangles {
        let [a, b, c] = t.map(|i| points[i as usize]);
        t.iter().for_each(|&i| normals[i as usize] += (b - a).cross(c - a));
    }
    let mut mesh = MeshData::default();
    for (p, normal) in points.into_iter().zip(normals) {
        // no lock of it is quite the shade of the next
        let shade = 0.82 + 0.3 * noise(p * 60.0, 3);
        mesh.add_vertex(p, normal.normalize_or(Vec3::Y), Material::new(Vec3::splat(shade), 0.55, 0.0, Surface::Hair));
    }
    mesh.indices = triangles.into_iter().flatten().collect();
    mesh
}

/// What a figure's bones are drawn from: its tints, then the bones.
pub(crate) fn hang(tints: &[Vec4; 4 * TINTS], bones: impl IntoIterator<Item = Mat4>, into: &mut Vec<Mat4>) -> u32 {
    into.extend(tints.chunks(4).map(|c| Mat4::from_cols(c[0], c[1], c[2], c[3])));
    let first = into.len() as u32;
    into.extend(bones);
    first
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloth::{SHIRT, SHOES, TROUSERS};

    #[test]
    fn a_figure_is_few_triangles_the_shape_of_the_person() {
        let t = flesh::man();
        let begun = std::time::Instant::now();
        let kind = |hair, hat, glasses| Kind { body: Dressed { build: t.build, worn: Vec::new() }, head: Head { hair, beard: false, hat, glasses } };
        let levels = make(&t, &[TROUSERS, SHIRT, SHOES], kind(Style::Short, None, false));
        println!("{:.0} ms", begun.elapsed().as_secs_f32() * 1e3);
        let begun = std::time::Instant::now();
        let others = [make(&t, &[TROUSERS, SHIRT, SHOES], kind(Style::Shaggy, Some(Hat::Beanie), true)), make(&t, &[TROUSERS, SHIRT, SHOES], kind(Style::Tail, None, true))];
        println!("again {:.0} ms", begun.elapsed().as_secs_f32() * 1e3);
        for (mesh, most) in [&levels, &others[0], &others[1]].into_iter().flat_map(|levels| levels.iter().zip(TRIANGLES)) {
            let count = mesh.indices.len() / 3;
            println!("{count} triangles, {} vertices", mesh.vertices.len());
            assert!(count * 20 <= most * 21 && count * 10 > most * 7, "{count} triangles for {most}");
            let (low, high) = mesh.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
            assert!(low.y < 0.02 && high.y > 1.72 && high.x > 0.2 && low.x < -0.2, "from {low} to {high}");
            assert!(mesh.vertices.iter().all(|v| v.bones.iter().all(|b| b & 0xffff < BONES as u32)));
        }
    }

    #[test]
    fn standing_bones_leave_a_figure_as_it_was_made() {
        let bones = bent()[0];
        assert!(bones.iter().all(|b| b.abs_diff_eq(Mat4::IDENTITY, 0.0) || b.transform_point3(Vec3::new(0.2, 0.75, 0.0)).distance(Vec3::new(0.2, 0.75, 0.0)) < 0.002), "{bones:?}");
        assert!(crate::gait::Pose::STOOD.bends.iter().all(|b| *b == Quat::IDENTITY));
    }
}
