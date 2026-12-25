use crate::print::{Print, Prints};
use crate::ui::letter_prints;
use crate::anatomy::{Anatomy, GpuPart};
use crate::camera::Camera;
use crate::film::{FilmBlock, Films};
use crate::mesh::{Material, MeshData, Vertex};
use crate::sky::{self, Sky};
use crate::ui::UiQuad;
use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Quat, Vec2, Vec3, Vec3Swizzles, Vec4};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

const SHADOW_SIZE: u32 = 1536;
const SHADOW_CASCADES: usize = 3;
const SHADOW_LAYERS: usize = 5;
const SHADOW_ORDER: [usize; 8] = [2, 1, 2, 0, 2, 1, 2, 3];
/// Estimate: these cover the street at useful texel sizes without adding another map.
const SHADOW_RADII: [f32; SHADOW_CASCADES] = [48.0, 16.0, 6.0];
const SHADOW_AHEAD: [f32; SHADOW_CASCADES] = [0.0, 2.0, 4.0];
/// The map just in front of the eye, out to 1.9 m, which takes in someone close enough to fight: its texels are 1.3 mm.
/// The near cascade's are 7.8 mm, and a shadow's edge stepped by them across skin close to, where one cast from a few
/// tens of centimetres off is a millimetre or two wide.
const CLOSE_MAP: usize = 4;
const CLOSE_RADIUS: f32 = 1.0;
const CLOSE_AHEAD: f32 = 0.9;
const BLOOM_LEVELS: usize = 5;
const MAX_LIGHTS: usize = 256;
/// Rooms with lamps of their own that can be lit at once: the nearest that are in sight, if there are more.
pub const MOST_ROOMS: usize = 32;
/// How far off a room's still lit by its lamps, m: this, and this many times as far as it's across.
const ROOM_SEEN: (f32, f32) = (30.0, 2.5);
/// The thickest a wall between two rooms can be and still be lit through a doorway in it by both, m.
const MOST_WALL: f32 = 0.7;
/// How far inside a wall's faces what's inside it stops. A room's light fades over 0.25 m either side of its walls
/// (`room_share`), so this way the three add up to all of it right through, and the faces are still lit by their own rooms.
const WITHIN_WALL: f32 = 0.175;
const GPU_PASS_COUNT: usize = 27;
const GPU_PASS_NAMES: [&str; GPU_PASS_COUNT] = [
    "shadow_0", "shadow_1", "shadow_2", "shadow_3", "gbuffer", "decals", "ao", "ao_blur", "lighting", "glass", "particles", "history", "bloom_down_0", "bloom_down_1", "bloom_down_2", "bloom_down_3", "bloom_down_4", "meter", "bloom_up_0", "bloom_up_1", "bloom_up_2", "bloom_up_3", "post", "fxaa", "shadow_close", "meter_rows", "blood",
];

const ALBEDO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const MATERIAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const AO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
// what blood there is on whatever's at each pixel, added up over every mark there (see `fs_blood` in decal.wgsl)
const BLOOD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
// the tonemapped picture, display-encoded, with its brightness in alpha for the edge finder
const LDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
// each row's sum for the exposure meter and what it's weighed by, in full precision: summed again they're the average
const METER_ROWS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Float;
/// The exposure meter's grid of samples, as many each way: one row to a pixel of `meter_rows`.
const METER_GRID: u32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeshId(u32);

impl MeshId {
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DrawItem {
    pub mesh: MeshId,
    pub transform: Mat4,
    /// Offset into the procedural detail pattern. Fracture pieces pass their offset in the parent.
    pub detail_origin: Vec3,
    /// Flesh that shows a body's insides (see `Renderer::add_anatomy`) where it's cut: the body's
    /// height over the 1.75 m the anatomy is drawn for, and which anatomy it is, by what `add_anatomy` gave. Its
    /// detail space must then be the body's standing frame at that size.
    pub anatomy: Option<(f32, u32)>,
    /// Glass only: where its cracks started (xyz, world space) and how far they've run so far (w).
    /// Fracture edges further out than that aren't drawn yet. `NO_CRACK` shows them all.
    pub crack_front: Vec4,
    /// People only: x pallor, y cyanosis, z belly swelling, w thigh swelling, + for the left thigh, - the right.
    pub skin: Vec4,
    /// One of many hung from the same mesh, a figure in a crowd: where its own bones start in `Frame::bones`, with its
    /// `TINTS` just before them. They're in the space `transform` puts in the world.
    pub hangs: Option<u32>,
}

/// Matrices before a figure's bones that hold its eight tints, a column each (see `Vertex::tinted`).
pub const TINTS: usize = 2;

impl DrawItem {
    pub const NO_CRACK: Vec4 = Vec4::new(0.0, 0.0, 0.0, f32::MAX);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecalKind {
    Blood,
    Scorch,
    /// Bullet marks: in brick and stone, metal, wood, and anything else.
    Crater,
    MetalHole,
    WoodHole,
    Hole,
    /// Cuts an edge leaves, running along local X: in wood or stone, and in metal.
    Gash,
    Scratch,
    Skid,
}

/// Projected box. Maps the unit cube [-1, 1]³ to world; paints along local Y.
#[derive(Clone, Copy, Debug)]
pub struct Decal {
    pub transform: Mat4,
    pub kind: DecalKind,
    pub age: f32,
    pub seed: f32,
    pub opacity: f32,
    /// Per-decal detail, for blood: x is what left it (see `fs_blood` in decal.wgsl) and z how deep it is, mm. 0 is part of
    /// a pool, 2 and 3 what's soaked in along a grain or a weave (z 0..1); 4 where a drop struck (y = spines round it, w =
    /// how low it skimmed in, 0..1) and 5 what ran down a wall from one (y = the box's width over its length), both with
    /// local X along the way the blood went. 6 is a length of a streak something bloody left (y = how far along it this is and
    /// w = half its box's length, m), and 7 to 9 a print, of a shoe, a bare foot or a hand, toes or fingers along local X (y =
    /// 1 for a left one, -1 for a right).
    pub detail: Vec4,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub radius: f32,
    pub velocity: Vec3,
    /// 0 for hard droplets, 1 for soft mist, -0.25 for a drop of blood; >= 1.5 encodes shockwave, muzzle flash, slash, or
    /// orb VFX. From -1 down to -2 it's a length of a stream of blood: `velocity` is then the way from one end to the
    /// other, `radius` its thickness, `color`'s alpha where its newer end is along the stream, in points, and the nearer
    /// -2 the more it has drawn into beads.
    pub softness: f32,
    pub color: Vec4,
}

#[derive(Clone, Copy, Debug)]
pub struct PointLight {
    pub position: Vec3,
    pub radius: f32,
    pub color: Vec3,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Sun {
    /// Points towards the sun.
    pub direction: Vec3,
    pub color: Vec3,
    pub intensity: f32,
    pub ambient: f32,
}

impl Default for Sun {
    fn default() -> Self {
        Self { direction: Vec3::new(0.4, 0.8, 0.3).normalize(), color: Vec3::new(1.0, 0.95, 0.88), intensity: 2.6, ambient: 1.0 }
    }
}

/// Somewhere lit by rows of lamps across its ceiling. In here that's what things are lit by: the sun and the sky stay outside.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    /// Its lowest corner, and its highest, at the ceiling.
    pub low: Vec3,
    pub high: Vec3,
    pub color: Vec3,
    /// What a white surface facing up gives back, on the scale of the sun's `intensity` over pi. 0 with the power off.
    pub light: f32,
    /// The rows of lamps run along x: the z of one of them, and how far apart they are.
    pub lamps: [f32; 2],
    /// How high they are: its ceiling, or lower if they hang from it. Nothing over them shades what's under them.
    pub hung: f32,
}

/// A room, and how far it's turned about its middle, radians about y.
#[derive(Clone, Copy)]
struct Turned {
    room: Room,
    turn: f32,
    /// It's what's inside the wall between two others, seen in a doorway or a hole through it.
    in_wall: bool,
}

impl Turned {
    fn middle(&self) -> Vec3 {
        (self.room.low + self.room.high) * 0.5
    }

    /// Where a point would be if the room were turned back square.
    fn back(&self, p: Vec3) -> Vec3 {
        if self.turn == 0.0 { p } else { self.middle() + Quat::from_rotation_y(-self.turn) * (p - self.middle()) }
    }

    /// The box its light's worked out from.
    fn lit(&self) -> Room {
        let wide = self.room.high - self.room.low;
        let into = if !self.in_wall { Vec3::ZERO } else if wide.x < wide.z { Vec3::X } else { Vec3::Z } * WITHIN_WALL;
        Room { low: self.room.low + into, high: self.room.high - into, ..self.room }
    }

    fn holds(&self, p: Vec3) -> bool {
        let p = self.back(p);
        p.cmpge(self.room.low - 0.1).all() && p.cmple(self.room.high).all()
    }

    fn away(&self, p: Vec3) -> f32 {
        let p = self.back(p);
        p.distance(p.clamp(self.room.low, self.room.high))
    }

    /// Whether any of it could be on the inner side of all of `planes`. Its light goes a little way into its walls.
    fn within(&self, planes: &[Vec4; 6]) -> bool {
        let (middle, half) = (self.middle(), (self.room.high - self.room.low) * 0.5 + 0.3);
        let turn = Quat::from_rotation_y(self.turn);
        planes.iter().all(|p| {
            let n = p.truncate();
            n.dot(middle) + p.w + (turn * (Vec3::X * half.x)).dot(n).abs() + (turn * (Vec3::Z * half.z)).dot(n).abs() + (half.y * n.y).abs() >= 0.0
        })
    }
}

/// The inside of the wall between two rooms: as much of it as has one of them on either side, lit half by each. The lamps' light
/// stops at a room's walls, so the sides of a doorway through one were dark between two bright rooms.
fn inside_wall(a: &Room, b: &Room) -> Option<Room> {
    // where they're both alongside it, and across it, where the one ends and the other starts
    let (from, to) = (a.low.max(b.low), a.high.min(b.high));
    let walled = |across: usize, along: usize| {
        let thick = from[across] - to[across];
        (0.05..MOST_WALL).contains(&thick) && to[along] - from[along] > 0.5 && to.y - from.y > 0.5
    };
    let lights = a.light + b.light;
    let color = if lights > 0.0 { (a.color * a.light + b.color * b.light) / lights } else { a.color };
    (walled(0, 2) || walled(2, 0)).then(|| Room { low: from.min(to), high: from.max(to), color, light: 0.5 * lights, hung: a.hung.min(b.hung), ..*a })
}

/// The rooms that anything in the picture can be in, no more than can be lit. In the order they came: a point that's in two is
/// taken to be in the first.
fn rooms_in_sight(frame: &Frame, planes: &[Vec4; 6]) -> Vec<Turned> {
    let eye = frame.camera.position;
    let near = |r: &Room, away: f32| away < ROOM_SEEN.0 + ROOM_SEEN.1 * (r.high - r.low).xz().length();
    let square = |room: Room, in_wall: bool| Turned { room, turn: 0.0, in_wall };
    let straight: Vec<Room> = frame.rooms.iter().copied().filter(|&room| near(&room, square(room, false).away(eye))).collect();
    let walls = straight.iter().enumerate().flat_map(|(k, a)| straight[..k].iter().filter_map(move |b| inside_wall(a, b)));
    let all = straight.iter().map(|&room| square(room, false));
    let all = all.chain(frame.turned_rooms.iter().map(|&(room, turn)| Turned { room, turn, in_wall: false })).chain(walls.map(|room| square(room, true)));
    let mut seen: Vec<(usize, f32, Turned)> = all
        .enumerate()
        .map(|(k, room)| (k, room.away(eye), room))
        .filter(|(_, away, r)| near(&r.room, *away) && r.within(planes))
        .collect();
    if seen.len() > MOST_ROOMS {
        seen.sort_by(|a, b| a.1.total_cmp(&b.1));
        seen.truncate(MOST_ROOMS);
        seen.sort_by_key(|room| room.0);
    }
    seen.into_iter().map(|room| room.2).collect()
}

/// Which room the eye is in. In a doorway it's whichever of the two is nearer.
fn room_of_the_eye(rooms: &[Turned], eye: Vec3) -> Option<usize> {
    let held = rooms.iter().position(|r| r.holds(eye))?;
    let nearest = |k: &usize, l: &usize| rooms[*k].away(eye).total_cmp(&rooms[*l].away(eye));
    if rooms[held].in_wall { (0..rooms.len()).filter(|&k| !rooms[k].in_wall).min_by(nearest) } else { Some(held) }
}

pub struct Frame<'a> {
    pub camera: &'a Camera,
    pub sun: Sun,
    pub time: f32,
    pub items: &'a [DrawItem],
    /// The tints and bones of everything that has its own (see `DrawItem::hangs`), one after another.
    pub bones: &'a [Mat4],
    pub decals: &'a [Decal],
    pub particles: &'a [Particle],
    pub lights: &'a [PointLight],
    /// Of these and the turned ones, those in sight are lit, the nearest `MOST_ROOMS` if there are more.
    pub rooms: &'a [Room],
    /// Rooms that don't stand square, as they would if they did, and how far each is turned about its middle, radians about y.
    pub turned_rooms: &'a [(Room, f32)],
    /// Drawn over everything else.
    pub ui: &'a [UiQuad],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: Mat4,
    inv_view_proj: Mat4,
    light_view_proj: [Mat4; SHADOW_LAYERS],
    prev_view_proj: Mat4,
    camera_pos: Vec4,
    sun_dir: Vec4,
    sun_color: Vec4,
    screen: Vec4,
    params: Vec4,
    output: Vec4,
    features: Vec4,
    adapt: Vec4,
    /// How near anything's drawn, and what that and how far come to in the depth of what's between.
    depths: Vec4,
    sky_light: [Vec4; 9],
    /// How many rooms there are, and which the eye is in, plus one.
    indoors: Vec4,
    rooms: [GpuRoom; MOST_ROOMS],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct GpuRoom {
    /// w: its light.
    low: Vec4,
    /// w: how far apart its rows of lamps are.
    high: Vec4,
    /// w: where one of the rows is.
    color: Vec4,
    /// The cosine and sine of how far it's turned, and the x and z it's turned about.
    turn: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    model: Mat4,
    detail: Vec4,
    /// x: 1 if cut flesh shows the anatomy, y: what scales its detail space to the anatomy's.
    anatomy: Vec4,
    crack_front: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DecalInstance {
    model: Mat4,
    inverse: Mat4,
    params: Vec4,
    detail: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ParticleInstance {
    pos_size: Vec4,
    velocity: Vec4,
    color: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuLight {
    position: Vec4,
    color: Vec4,
}

enum MeshStorage {
    Pooled { base_vertex: i32, vertex_count: u32, first_index: u32, index_count: u32 },
    Standalone { vertices: GrowBuffer, indices: GrowBuffer, index_count: u32 },
}

impl MeshStorage {
    fn is_empty(&self) -> bool {
        match self {
            Self::Pooled { index_count, .. } | Self::Standalone { index_count, .. } => *index_count == 0,
        }
    }
}

struct GpuMesh {
    storage: MeshStorage,
    /// What it was made from, if it's to be had back (see `mesh_data`).
    kept: Option<Box<MeshData>>,
    transparent: bool,
    refs: u32,
    bounds: (Vec3, f32),
    /// For each bone the mesh could hang from, the box round the vertices that go with it, where they are before
    /// they're moved (see `hung_bounds`); empty, with its corners crossed, for a bone none of them go with. None if a
    /// vertex names a bone past `MOST_BONES`.
    hung: Option<Vec<(Vec3, Vec3)>>,
}

/// A mesh in the card's memory with nothing drawing it yet (see `MeshMaker`).
pub struct MadeMesh(GpuMesh);

/// A mesh with what drawing it needs to know worked out, which takes going over every corner of it a few times. Any thread can.
pub struct PackedMesh {
    pub data: MeshData,
    transparent: bool,
    bounds: (Vec3, f32),
    hung: Option<Vec<(Vec3, Vec3)>>,
}

impl PackedMesh {
    pub fn new(data: MeshData) -> PackedMesh {
        PackedMesh { transparent: is_transparent(&data), bounds: mesh_bounds(&data), hung: bone_boxes(Some(&[]), &data.vertices), data }
    }
}

/// The way to where there's room for a mesh among the others on the card (see `Renderer::find_room`), for any thread to send it by.
pub struct Sending {
    queue: wgpu::Queue,
    vertices: (wgpu::Buffer, u64),
    indices: (wgpu::Buffer, u64),
    /// Held for as long as the buffers mustn't be changed for bigger ones.
    _under_way: Arc<()>,
}

impl Sending {
    pub fn send(self, mesh: &PackedMesh) {
        // a little at a time: whoever's drawing waits while each is taken
        const EACH: usize = 1 << 18;
        for (to, bytes) in [(&self.vertices, bytemuck::cast_slice::<_, u8>(&mesh.data.vertices)), (&self.indices, bytemuck::cast_slice(&mesh.data.indices))] {
            for (k, bytes) in bytes.chunks(EACH).enumerate() {
                self.queue.write_buffer(&to.0, to.1 + (k * EACH) as u64, bytes);
            }
        }
    }
}

/// Puts meshes in the card's memory from any thread, so that a big one needn't hold up a frame.
#[derive(Clone)]
pub struct MeshMaker(wgpu::Device);

impl MeshMaker {
    pub fn make(&self, data: &MeshData) -> MadeMesh {
        let buffer = |contents: &[u8], usage: wgpu::BufferUsages| {
            let usage = usage | wgpu::BufferUsages::COPY_DST;
            GrowBuffer { buffer: self.0.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents, usage }), usage }
        };
        MadeMesh(GpuMesh {
            storage: MeshStorage::Standalone {
                vertices: buffer(bytemuck::cast_slice(&data.vertices), wgpu::BufferUsages::VERTEX),
                indices: buffer(bytemuck::cast_slice(&data.indices), wgpu::BufferUsages::INDEX),
                index_count: data.indices.len() as u32,
            },
            kept: None,
            transparent: is_transparent(data),
            refs: 1,
            bounds: mesh_bounds(data),
            hung: bone_boxes(Some(&[]), &data.vertices),
        })
    }
}

/// Draws to make together: a run of the indirect commands, or one mesh with its own buffers.
enum Run {
    Pooled { from: u32, count: u32 },
    Single((MeshId, std::ops::Range<u32>)),
}

/// The furthest a person's skin is pushed out past its vertices, m: by a belly and a thigh swelling with blood
/// (`vs_main` in gbuffer.wgsl).
const SWELLING: f32 = 0.025 + 0.018;
/// How far a figure's arms and legs can go out of the ball round its mesh stood at rest, m: an arm held straight out.
const REACHES: f32 = 0.45;
/// More bones than any mesh hangs from: a person has a few dozen. A vertex naming one further on is marked, as a hole's
/// lining is with the largest number there is, not hung, and its mesh is drawn wherever it is.
const MOST_BONES: usize = 1024;

/// Anything smaller than this many times its distance isn't drawn, about two pixels across; shadows
/// are missed less, so theirs go sooner.
const SMALLEST_SEEN: f32 = 0.003;
const SMALLEST_SHADOW: f32 = 0.006;
/// And a mark on a surface, about half a pixel: the finest spatter goes at a few metres.
const SMALLEST_MARK: f32 = 0.0008;

struct DecalMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

const VERTEX_SIZE: u64 = std::mem::size_of::<Vertex>() as u64;
const INDEX_SIZE: u64 = std::mem::size_of::<u32>() as u64;

/// Vertex/instance buffer that grows when it runs out of room.
struct GrowBuffer {
    buffer: wgpu::Buffer,
    usage: wgpu::BufferUsages,
}

impl GrowBuffer {
    fn new(device: &wgpu::Device, usage: wgpu::BufferUsages, size: u64) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC;
        Self { buffer: device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false }), usage }
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        if data.len() as u64 > self.buffer.size() {
            let size = (data.len() as u64).next_power_of_two();
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: self.usage, mapped_at_creation: false });
        }
        queue.write_buffer(&self.buffer, 0, data);
    }

    /// Makes room for `size` bytes, keeping what's there. The card copies it across itself: sent again from here, a few hundred
    /// megabytes held a frame up for half a second.
    fn hold(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: u64) {
        if size <= self.buffer.size() {
            return;
        }
        let bigger = device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: self.usage, mapped_at_creation: false });
        let mut copy = device.create_command_encoder(&Default::default());
        copy.copy_buffer_to_buffer(&self.buffer, 0, &bigger, 0, self.buffer.size());
        queue.submit([copy.finish()]);
        self.buffer = bigger;
    }
}

/// Everything that depends on the window size.
struct Targets {
    albedo: wgpu::TextureView,
    normal: wgpu::TextureView,
    material: wgpu::TextureView,
    blood: wgpu::TextureView,
    depth: wgpu::TextureView,
    hdr: wgpu::TextureView,
    ao: wgpu::TextureView,
    ao_blurred: wgpu::TextureView,
    history: wgpu::TextureView,
    meter: wgpu::TextureView,
    meter_rows: wgpu::TextureView,
    ldr: wgpu::TextureView,
    lighting_bind: wgpu::BindGroup,
    ao_bind: wgpu::BindGroup,
    ao_blur_bind: wgpu::BindGroup,
    decal_bind: wgpu::BindGroup,
    post_bind: wgpu::BindGroup,
    bloom: [wgpu::TextureView; BLOOM_LEVELS],
    history_bind: wgpu::BindGroup,
    meter_rows_bind: wgpu::BindGroup,
    meter_bind: wgpu::BindGroup,
    fxaa_bind: wgpu::BindGroup,
    bloom_down_bind: [wgpu::BindGroup; BLOOM_LEVELS],
    bloom_up_bind: [wgpu::BindGroup; BLOOM_LEVELS - 1],
}

/// What a frame drew, and what the processor took over it: the picture first in each pair, glass and all, then every shadow map
/// that was drawn for it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drew {
    /// Things there were to draw, before any were left out.
    pub things: u32,
    pub commands: [u32; 2],
    pub copies: [u32; 2],
    pub triangles: [u64; 2],
    /// Seconds picking out what's in sight and putting it in order, sending it to the card, writing down the passes and handing
    /// them over.
    pub picking: f32,
    pub sending: f32,
    pub writing: f32,
    pub handing: f32,
}

/// Where the card's times for a frame are read back from. It's a frame or two behind, so there are a few of them.
struct Reading {
    buffer: wgpu::Buffer,
    /// 0 with nothing in it, 1 on its way and 2 there to be read.
    state: Arc<AtomicU8>,
    written: u32,
}

struct GpuTimes {
    query_set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readings: Vec<Reading>,
    /// Each pass's milliseconds in the last frame that's come back.
    last: [f32; GPU_PASS_COUNT],
    /// Whether it prints the average of them every so often.
    says: bool,
    /// Which passes wrote their times this frame, a bit each. Only those are resolved: a query no pass has written
    /// since it was made was never reset, and Vulkan's resolve waits on it for ever, which loses the device.
    written: std::cell::Cell<u32>,
    sums: [f64; GPU_PASS_COUNT],
    frames: u32,
    timestamp_period: f32,
}

impl GpuTimes {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let query_set = device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("gpu times"), ty: wgpu::QueryType::Timestamp, count: (GPU_PASS_COUNT * 2) as u32 });
        // each pass's pair resolves to a slot of its own, since a resolve has to start on that boundary
        let size = GPU_PASS_COUNT as u64 * wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu times resolve"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::QUERY_RESOLVE,
            mapped_at_creation: false,
        });
        let reading = || Reading {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gpu times"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            state: Arc::new(AtomicU8::new(0)),
            written: 0,
        };
        Self {
            query_set,
            resolve,
            readings: (0..4).map(|_| reading()).collect(),
            last: [0.0; GPU_PASS_COUNT],
            says: false,
            written: std::cell::Cell::new(0),
            sums: [0.0; GPU_PASS_COUNT],
            frames: 0,
            timestamp_period: queue.get_timestamp_period(),
        }
    }
}

pub struct Renderer {
    adapter_name: String,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    srgb_surface: bool,
    /// Share of the window's resolution the scene is drawn at before it's scaled up to fill it.
    scale: f32,

    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    globals_layout: wgpu::BindGroupLayout,
    sky: Sky,
    sky_texture: wgpu::Texture,
    sky_direction: Vec3,
    sky_sunlight: Vec3,
    /// Every skinned mesh's bones, set each frame, and the buffer they go up in.
    skins: Vec<(MeshId, Vec<Mat4>)>,
    bones: GrowBuffer,
    /// The blood lying on people (see `write_film`), and what the clock its blocks are stamped by says now.
    films: Films,
    pub film_clock: f32,
    anatomy_layout: wgpu::BindGroupLayout,
    /// What cut flesh shows, one for each build of body (see `add_anatomy`); the first is nothing at all.
    anatomies: Vec<wgpu::BindGroup>,
    lights: wgpu::Buffer,
    noise: (wgpu::TextureView, wgpu::Sampler),
    prints: Prints,
    instances: GrowBuffer,
    /// Draw commands for the card to read for itself, if it can.
    indirect: Option<GrowBuffer>,
    /// Which of the two shadow maps was drawn last.
    shadow_drawn: usize,
    shadow_view_proj: [Mat4; SHADOW_LAYERS],
    decal_instances: GrowBuffer,
    /// How many of those are marks, which go first, and how many there are with the blood.
    marks_drawn: u32,
    decals_drawn: u32,
    particle_instances: GrowBuffer,
    ui_instances: GrowBuffer,
    ui_pipeline: wgpu::RenderPipeline,

    meshes: Vec<Option<GpuMesh>>,
    free_meshes: Vec<u32>,
    shared_meshes: HashMap<u64, MeshId>,
    mesh_keys: HashMap<MeshId, u64>,
    pool_vertices: GrowBuffer,
    pool_indices: GrowBuffer,
    /// How many vertices and indices of the pool have been given out, those given back since among them.
    pool_used: [u32; 2],
    sending: Arc<()>,
    /// Bytes on their way to the card since anything was last handed over to it (see `hand_over`).
    unsent: u64,
    /// Stretches of the pool nothing uses any more, as `[base_vertex, vertices, first_index, indices]`.
    free_ranges: Vec<[u32; 4]>,
    decal_cube: DecalMesh,

    shadow_pipeline: wgpu::RenderPipeline,
    gbuffer_pipeline: wgpu::RenderPipeline,
    skin_pipeline: wgpu::RenderPipeline,
    decal_pipeline: wgpu::RenderPipeline,
    blood_pipeline: wgpu::RenderPipeline,
    lighting_pipeline: wgpu::RenderPipeline,
    ao_pipeline: wgpu::RenderPipeline,
    ao_blur_pipeline: wgpu::RenderPipeline,
    particle_pipeline: wgpu::RenderPipeline,
    post_pipeline: wgpu::RenderPipeline,
    fxaa_pipeline: wgpu::RenderPipeline,
    history_pipeline: wgpu::RenderPipeline,
    bloom_first_pipeline: wgpu::RenderPipeline,
    bloom_down_pipeline: wgpu::RenderPipeline,
    bloom_up_pipeline: wgpu::RenderPipeline,
    meter_rows_pipeline: wgpu::RenderPipeline,
    meter_pipeline: wgpu::RenderPipeline,
    glass_pipeline: wgpu::RenderPipeline,
    /// The shadow maps, for a pane to find what it mirrors on the one that looks straight down.
    glass_bind: wgpu::BindGroup,
    hidden_head_mesh: Option<MeshId>,
    hidden_head_walls: Option<MeshId>,
    own_meshes: Vec<MeshId>,

    lighting_layout: wgpu::BindGroupLayout,
    ao_layout: wgpu::BindGroupLayout,
    decal_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    bloom_layout: wgpu::BindGroupLayout,
    shadow_views: [wgpu::TextureView; SHADOW_LAYERS],
    shadow_maps: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    targets: Targets,

    pub exposure: f32,
    bloom_enabled: bool,
    antialiasing_enabled: bool,
    adaptive_exposure_enabled: bool,
    cascaded_shadows_enabled: bool,
    ssao_enabled: bool,
    reflections_enabled: bool,
    particles_enabled: bool,
    last_frame_time: Option<f32>,
    last_camera_pos: Option<Vec3>,
    prev_view_proj: Mat4,
    history_valid: bool,
    gpu_times: Option<GpuTimes>,
    drew: Drew,
    /// Seconds drawing has waited on the window since `waited` last asked: for somewhere to draw, which is where a
    /// frame waits for the card to catch up, and for it to take what was drawn.
    waiting: f32,
    screenshot: Option<std::path::PathBuf>,
    /// Off for a run that's timed: a picture stops everything while it's read back and saved.
    pub takes_pictures: bool,
}

fn shader(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    let source = format!("{}\n{}", include_str!("shaders/common.wgsl"), source);
    device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) })
}

fn texture_entry(binding: u32, sample_type: wgpu::TextureSampleType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    }
}

const UNFILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: false };

/// The most samples a supersampled scene is drawn with: four to each pixel of the game's 1280 by 720 window, which is
/// what its cost was measured at (a few milliseconds a frame on a desktop card).
const MOST_SAMPLES: f32 = 2560.0 * 1440.0;

/// The size the scene is drawn at for a surface, at `scale` of its resolution, though no bigger than the largest
/// texture the card is asked to take: twice a 5K window would be past it. Drawn finer than the window, it's held to
/// `MOST_SAMPLES`, so a bigger window gets fewer samples to a pixel rather than a frame that costs several times more.
fn inner_size(config: &wgpu::SurfaceConfiguration, scale: f32) -> (u32, u32) {
    let pixels = config.width as f32 * config.height as f32;
    let scale = if scale > 1.0 { scale.min((MOST_SAMPLES / pixels).sqrt()).max(1.0) } else { scale };
    let scale = scale.min(wgpu::Limits::default().max_texture_dimension_2d as f32 / config.width.max(config.height) as f32);
    (((config.width as f32 * scale) as u32).max(1), ((config.height as f32 * scale) as u32).max(1))
}

/// The random lattice `noise3` in common.wgsl reads: a cube of numbers between 0 and 1, repeating every
/// way. Looked up once per call instead of hashing eight corners, it's most of what surfaces cost.
fn noise_texture(device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::TextureView, wgpu::Sampler) {
    const SIDE: u32 = 64;
    // as half floats: eight bits would show in the bumps
    let half = |x: f32| {
        let bits = x.to_bits();
        let exponent = (bits >> 23) as i32 - 112;
        if exponent <= 0 { 0 } else { ((exponent as u16) << 10) | ((bits >> 13) & 0x3ff) as u16 }
    };
    let mut seed = 0x9E37_79B9u32;
    let numbers: Vec<u16> = (0..SIDE * SIDE * SIDE)
        .map(|_| {
            // xorshift
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            half((seed >> 8) as f32 / (1 << 24) as f32)
        })
        .collect();
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("noise"),
            size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: SIDE },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(&numbers),
    );
    let repeat = wgpu::AddressMode::Repeat;
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: repeat,
        address_mode_v: repeat,
        address_mode_w: repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    (texture.create_view(&Default::default()), sampler)
}

#[allow(clippy::too_many_arguments)]
fn globals_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    bones: &wgpu::Buffer,
    films: &Films,
    (noise, repeating): &(wgpu::TextureView, wgpu::Sampler),
    sky: &wgpu::TextureView,
    prints: &Prints,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("globals"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: bones.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(noise) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(repeating) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(sky) },
            wgpu::BindGroupEntry { binding: 7, resource: films.table.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 8, resource: films.blocks.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&prints.view) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&prints.sampler) },
        ],
    })
}

fn sky_texture(device: &wgpu::Device, queue: &wgpu::Queue, sky: &Sky) -> wgpu::Texture {
    device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("sky"),
            size: wgpu::Extent3d { width: sky::WIDTH, height: sky::HEIGHT, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(&sky.texels),
    )
}

fn render_target(device: &wgpu::Device, width: u32, height: u32, format: wgpu::TextureFormat) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn anatomy_bind_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, anatomy: &Anatomy) -> wgpu::BindGroup {
    let (outline, parts) = anatomy.gpu_parts();
    // a binding can't be empty, and one zero-sized sphere draws nothing
    let buffer = |label: &str, mut parts: Vec<GpuPart>| {
        if parts.is_empty() {
            parts.push(GpuPart::zeroed());
        }
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: bytemuck::cast_slice(&parts), usage: wgpu::BufferUsages::STORAGE })
    };
    let (outline, parts) = (buffer("outline", outline), buffer("anatomy", parts));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("anatomy"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: outline.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: parts.as_entire_binding() },
        ],
    })
}

fn instance_layout(attributes: &[wgpu::VertexAttribute], stride: usize) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout { array_stride: stride as u64, step_mode: wgpu::VertexStepMode::Instance, attributes }
}

const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4, 12 => Float32x4
];
const DECAL_ATTRIBUTES: [wgpu::VertexAttribute; 10] = wgpu::vertex_attr_array![
    6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4,
    10 => Float32x4, 11 => Float32x4, 12 => Float32x4, 13 => Float32x4, 14 => Float32x4, 15 => Float32x4
];
const PARTICLE_ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

fn color_target(format: wgpu::TextureFormat) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })
}

impl Renderer {
    pub fn new(window: Arc<Window>) -> Renderer {
        pollster::block_on(Renderer::new_async(window))
    }

    async fn new_async(window: Arc<Window>) -> Renderer {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance.create_surface(window).expect("failed to create surface");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("no suitable GPU adapter");
        // integrated graphics are fill-rate bound: drawing at three-quarters resolution and scaling up
        // halves the work for a little softness. A card of its own draws twice as fine each way instead, four
        // samples to a pixel, filtered down to the window (see `scene` in post.wgsl)
        let info = adapter.get_info();
        let scale = match info.device_type {
            wgpu::DeviceType::IntegratedGpu => 0.75,
            wgpu::DeviceType::DiscreteGpu => 2.0,
            _ => 1.0,
        };
        let gpu_times_enabled = std::env::var_os("GLENGINE_GPU_TIMES").is_some() && adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                // one command for thousands of draws, where the card can do it
                required_features: adapter.features() & (wgpu::Features::MULTI_DRAW_INDIRECT | wgpu::Features::INDIRECT_FIRST_INSTANCE | wgpu::Features::TIMESTAMP_QUERY),
                // the mesh pool is one buffer, and a wrecked street can outgrow the default 256 MB; and a shop has more than the
                // default 256 prints
                required_limits: wgpu::Limits { max_buffer_size: adapter.limits().max_buffer_size, max_texture_array_layers: adapter.limits().max_texture_array_layers, ..Default::default() },
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .expect("failed to create device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(caps.formats[0]);
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::AutoVsync
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | (caps.usages & wgpu::TextureUsages::COPY_SRC),
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let film_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                // the bones skinned meshes hang from (see `set_bones`)
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D3, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                film_entry(7),
                film_entry(8),
                // what's printed on things (see `add_prints`)
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bones = GrowBuffer::new(&device, wgpu::BufferUsages::STORAGE, 64 * 64);
        let noise = noise_texture(&device, &queue);
        let initial_sun = Sun::default();
        let sky = Sky::new(initial_sun.direction, initial_sun.color * initial_sun.intensity);
        let sky_texture = sky_texture(&device, &queue, &sky);
        let sky_view = sky_texture.create_view(&Default::default());
        let films = Films::new(&device);
        let mut prints = Prints::new(&device);
        prints.add(&device, &queue, &letter_prints());
        let globals_bind = globals_bind_group(&device, &globals_layout, &globals, &bones.buffer, &films, &noise, &sky_view, &prints);
        let anatomy_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let anatomy_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("anatomy"),
            entries: &[anatomy_entry(0), anatomy_entry(1)],
        });
        let anatomies = vec![anatomy_bind_group(&device, &anatomy_layout, &Anatomy::default())];

        let lights = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lights"),
            size: (MAX_LIGHTS * std::mem::size_of::<GpuLight>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let lighting_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lighting"),
            entries: &[
                texture_entry(0, UNFILTERED),
                texture_entry(1, UNFILTERED),
                texture_entry(2, UNFILTERED),
                texture_entry(3, wgpu::TextureSampleType::Depth),
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    ..texture_entry(4, wgpu::TextureSampleType::Depth)
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(7, UNFILTERED),
                texture_entry(8, UNFILTERED),
                texture_entry(9, UNFILTERED),
            ],
        });
        let ao_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ao"),
            entries: &[
                texture_entry(0, wgpu::TextureSampleType::Depth),
                texture_entry(1, UNFILTERED),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                texture_entry(4, UNFILTERED),
            ],
        });
        let decal_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("decal"),
            entries: &[texture_entry(0, wgpu::TextureSampleType::Depth), texture_entry(1, UNFILTERED)],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[texture_entry(0, UNFILTERED), texture_entry(1, UNFILTERED), texture_entry(2, UNFILTERED)],
        });
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom"),
            entries: &[texture_entry(0, UNFILTERED)],
        });

        let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow maps"),
            size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: SHADOW_LAYERS as u32 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_maps = shadow_texture.create_view(&Default::default());
        let shadow_views = std::array::from_fn(|map| {
            shadow_texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: map as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let pipeline_layout = |groups: &[&wgpu::BindGroupLayout]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, push_constant_ranges: &[] })
        };
        let scene_buffers = [Vertex::layout(), instance_layout(&INSTANCE_ATTRIBUTES, std::mem::size_of::<Instance>())];

        let shadow_shader = shader(&device, "shadow", include_str!("shaders/shadow.wgsl"));
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&pipeline_layout(&[&globals_layout])),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &scene_buffers,
            },
            fragment: None,
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let gbuffer_shader = shader(&device, "gbuffer", concat!(include_str!("shaders/gbuffer.wgsl"), include_str!("shaders/clothes.wgsl")));
        let gbuffer = |cull_mode, constants: &[(&str, f64)]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("gbuffer"),
                layout: Some(&pipeline_layout(&[&globals_layout, &anatomy_layout])),
                vertex: wgpu::VertexState {
                    module: &gbuffer_shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &scene_buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &gbuffer_shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions { constants, ..Default::default() },
                    targets: &[color_target(ALBEDO_FORMAT), color_target(NORMAL_FORMAT), color_target(MATERIAL_FORMAT)],
                }),
                primitive: wgpu::PrimitiveState { cull_mode, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        // what has no anatomy shows no insides
        let gbuffer_pipeline = gbuffer(Some(wgpu::Face::Back), &[("SHOWS_INSIDES", 0.0)]);
        // skin folds over itself where joints bend hard, so it's drawn from both sides
        let skin_pipeline = gbuffer(None, &[]);

        let decal_shader = shader(&device, "decal", include_str!("shaders/decal.wgsl"));
        let decal = |entry_point: &str, targets: &[Option<wgpu::ColorTargetState>]| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("decal"),
            layout: Some(&pipeline_layout(&[&globals_layout, &decal_layout])),
            vertex: wgpu::VertexState {
                module: &decal_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Vertex::position_layout(), instance_layout(&DECAL_ATTRIBUTES, std::mem::size_of::<DecalInstance>())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &decal_shader,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                targets,
            }),
            // back faces so decals still draw with the camera inside the box
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Front), ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        // of the material only roughness and metalness: occlusion and subsurface stay as the surface wrote them
        let over = |format, write_mask| Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask });
        let decal_pipeline = decal("fs_main", &[over(ALBEDO_FORMAT, wgpu::ColorWrites::COLOR), over(MATERIAL_FORMAT, wgpu::ColorWrites::RED | wgpu::ColorWrites::GREEN)]);
        let sum = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let blood_pipeline = decal("fs_blood", &[Some(wgpu::ColorTargetState { format: BLOOD_FORMAT, blend: Some(wgpu::BlendState { color: sum, alpha: sum }), write_mask: wgpu::ColorWrites::ALL })]);

        let lighting_shader = shader(&device, "lighting", include_str!("shaders/lighting.wgsl"));
        let lighting_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lighting"),
            layout: Some(&pipeline_layout(&[&globals_layout, &lighting_layout])),
            vertex: wgpu::VertexState {
                module: &lighting_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &lighting_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[color_target(HDR_FORMAT)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let ao_shader = shader(&device, "ao", include_str!("shaders/ao.wgsl"));
        let ao_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ao"),
            layout: Some(&pipeline_layout(&[&globals_layout, &ao_layout])),
            vertex: wgpu::VertexState {
                module: &ao_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &ao_shader,
                entry_point: Some("fs_ao"),
                compilation_options: Default::default(),
                targets: &[color_target(AO_FORMAT)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let ao_blur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ao blur"),
            layout: Some(&pipeline_layout(&[&globals_layout, &ao_layout])),
            vertex: wgpu::VertexState {
                module: &ao_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &ao_shader,
                entry_point: Some("fs_blur"),
                compilation_options: Default::default(),
                targets: &[color_target(AO_FORMAT)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let particle_shader = shader(&device, "particle", include_str!("shaders/particle.wgsl"));
        let particle_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("particle"),
            layout: Some(&pipeline_layout(&[&globals_layout, &decal_layout])),
            vertex: wgpu::VertexState {
                module: &particle_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[instance_layout(&PARTICLE_ATTRIBUTES, std::mem::size_of::<ParticleInstance>())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &particle_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let glass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glass"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
            ],
        });
        let glass_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass"),
            layout: &glass_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&shadow_maps) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
            ],
        });
        let glass_shader = shader(&device, "glass", include_str!("shaders/glass.wgsl"));
        let glass_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("glass"),
            layout: Some(&pipeline_layout(&[&globals_layout, &glass_layout])),
            vertex: wgpu::VertexState {
                module: &glass_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &scene_buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &glass_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            // panes are thin; both sides need to show
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let post_shader = shader(&device, "post", include_str!("shaders/post.wgsl"));
        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post"),
            layout: Some(&pipeline_layout(&[&globals_layout, &post_layout])),
            vertex: wgpu::VertexState {
                module: &post_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &post_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[color_target(LDR_FORMAT)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let fxaa_shader = shader(&device, "fxaa", include_str!("shaders/fxaa.wgsl"));
        let fxaa_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fxaa"),
            layout: Some(&pipeline_layout(&[&globals_layout, &bloom_layout])),
            vertex: wgpu::VertexState {
                module: &fxaa_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &fxaa_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[color_target(format)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let bloom_shader = shader(&device, "bloom", include_str!("shaders/post.wgsl"));
        let history_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("history"),
            layout: Some(&pipeline_layout(&[&globals_layout, &bloom_layout])),
            vertex: wgpu::VertexState {
                module: &bloom_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_shader,
                entry_point: Some("downsample"),
                compilation_options: Default::default(),
                targets: &[color_target(HDR_FORMAT)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let bloom_first_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bloom first"),
            layout: Some(&pipeline_layout(&[&globals_layout, &bloom_layout])),
            vertex: wgpu::VertexState {
                module: &bloom_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_shader,
                entry_point: Some("downsample_first"),
                compilation_options: Default::default(),
                targets: &[color_target(HDR_FORMAT)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let bloom_down_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bloom down"),
            layout: Some(&pipeline_layout(&[&globals_layout, &bloom_layout])),
            vertex: wgpu::VertexState {
                module: &bloom_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_shader,
                entry_point: Some("downsample"),
                compilation_options: Default::default(),
                targets: &[color_target(HDR_FORMAT)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let bloom_up_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bloom up"),
            layout: Some(&pipeline_layout(&[&globals_layout, &bloom_layout])),
            vertex: wgpu::VertexState {
                module: &bloom_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_shader,
                entry_point: Some("upsample"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let meter_blend = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
        };
        let meter_rows_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("meter rows"),
            layout: Some(&pipeline_layout(&[&globals_layout, &bloom_layout])),
            vertex: wgpu::VertexState {
                module: &bloom_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_shader,
                entry_point: Some("meter_rows"),
                compilation_options: Default::default(),
                targets: &[color_target(METER_ROWS_FORMAT)],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let meter_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("meter"),
            layout: Some(&pipeline_layout(&[&globals_layout, &bloom_layout])),
            vertex: wgpu::VertexState {
                module: &bloom_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_shader,
                entry_point: Some("meter"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(meter_blend), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let ui_shader = shader(&device, "ui", include_str!("shaders/ui.wgsl"));
        let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&pipeline_layout(&[&globals_layout])),
            vertex: wgpu::VertexState {
                module: &ui_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[instance_layout(&UiQuad::ATTRIBUTES, std::mem::size_of::<UiQuad>())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &ui_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let decal_cube = upload_decal_mesh(&device, &MeshData::cuboid(Vec3::ONE, Material::CONCRETE));
        let instance_usage = wgpu::BufferUsages::VERTEX;
        let gpu_times = gpu_times_enabled.then(|| GpuTimes { says: true, ..GpuTimes::new(&device, &queue) });
        let mut renderer = Renderer {
            adapter_name: info.name,
            noise,
            prints,
            instances: GrowBuffer::new(&device, instance_usage, 64 * 1024),
            indirect: device
                .features()
                .contains(wgpu::Features::MULTI_DRAW_INDIRECT | wgpu::Features::INDIRECT_FIRST_INSTANCE)
                .then(|| GrowBuffer::new(&device, wgpu::BufferUsages::INDIRECT, 64 * 1024)),
            shadow_drawn: 0,
            shadow_view_proj: [Mat4::IDENTITY; SHADOW_LAYERS],
            decal_instances: GrowBuffer::new(&device, instance_usage, 64 * 1024),
            marks_drawn: 0,
            decals_drawn: 0,
            particle_instances: GrowBuffer::new(&device, instance_usage, 64 * 1024),
            ui_instances: GrowBuffer::new(&device, instance_usage, 64 * 1024),
            ui_pipeline,
            pool_vertices: GrowBuffer::new(&device, wgpu::BufferUsages::VERTEX, 2 * 1024 * 1024),
            pool_indices: GrowBuffer::new(&device, wgpu::BufferUsages::INDEX, 1024 * 1024),
            targets: Targets::new(&device, inner_size(&config, scale), (config.width, config.height), &lighting_layout, &ao_layout, &decal_layout, &post_layout, &bloom_layout, &shadow_maps, &shadow_sampler, &lights),
            surface,
            device,
            queue,
            srgb_surface: format.is_srgb(),
            scale,
            config,
            globals,
            globals_bind,
            globals_layout,
            sky,
            sky_texture,
            sky_direction: initial_sun.direction.normalize(),
            sky_sunlight: initial_sun.color * initial_sun.intensity,
            skins: Vec::new(),
            bones,
            films,
            film_clock: 0.0,
            anatomy_layout,
            anatomies,
            lights,
            meshes: Vec::new(),
            free_meshes: Vec::new(),
            shared_meshes: HashMap::new(),
            mesh_keys: HashMap::new(),
            pool_used: [0; 2],
            sending: Arc::new(()),
            unsent: 0,
            free_ranges: Vec::new(),
            decal_cube,
            shadow_pipeline,
            gbuffer_pipeline,
            skin_pipeline,
            decal_pipeline,
            blood_pipeline,
            lighting_pipeline,
            ao_pipeline,
            ao_blur_pipeline,
            particle_pipeline,
            post_pipeline,
            fxaa_pipeline,
            history_pipeline,
            bloom_first_pipeline,
            bloom_down_pipeline,
            bloom_up_pipeline,
            meter_rows_pipeline,
            meter_pipeline,
            glass_pipeline,
            glass_bind,
            hidden_head_mesh: None,
            hidden_head_walls: None,
            own_meshes: Vec::new(),
            lighting_layout,
            ao_layout,
            decal_layout,
            post_layout,
            bloom_layout,
            shadow_views,
            shadow_maps,
            shadow_sampler,
            exposure: 1.0,
            bloom_enabled: true,
            antialiasing_enabled: true,
            adaptive_exposure_enabled: true,
            cascaded_shadows_enabled: true,
            ssao_enabled: true,
            reflections_enabled: true,
            particles_enabled: true,
            last_frame_time: None,
            last_camera_pos: None,
            prev_view_proj: Mat4::IDENTITY,
            history_valid: false,
            gpu_times,
            drew: Drew::default(),
            waiting: 0.0,
            screenshot: None,
            takes_pictures: true,
        };
        renderer.resize(size.width, size.height);
        renderer
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Draws the scene at `scale` of the window's resolution (0.25 to 2) and scales it to fill it: below 1 for speed,
    /// above for smoothness, every pixel then a blend of the samples round it.
    pub fn set_render_scale(&mut self, scale: f32) {
        self.scale = scale.clamp(0.25, 2.0);
        self.resize(self.config.width, self.config.height);
    }

    pub fn set_bloom_enabled(&mut self, enabled: bool) {
        self.bloom_enabled = enabled;
    }

    /// Smooths jagged edges on the finished picture (FXAA); the UI is drawn after it, so text stays sharp. A scene drawn
    /// finer than the window (see `set_render_scale`) has its edges smoothed already and isn't touched.
    pub fn set_antialiasing_enabled(&mut self, enabled: bool) {
        self.antialiasing_enabled = enabled;
    }

    pub fn set_adaptive_exposure_enabled(&mut self, enabled: bool) {
        self.adaptive_exposure_enabled = enabled;
    }

    pub fn set_cascaded_shadows_enabled(&mut self, enabled: bool) {
        self.cascaded_shadows_enabled = enabled;
    }

    pub fn set_ssao_enabled(&mut self, enabled: bool) {
        self.ssao_enabled = enabled;
    }

    pub fn set_reflections_enabled(&mut self, enabled: bool) {
        self.reflections_enabled = enabled;
    }

    pub fn set_particles_enabled(&mut self, enabled: bool) {
        self.particles_enabled = enabled;
    }

    pub fn set_hidden_head_mesh(&mut self, mesh: Option<MeshId>) {
        self.hidden_head_mesh = mesh;
        self.hidden_head_walls = None;
    }

    pub fn set_hidden_head_meshes(&mut self, skin: Option<MeshId>, walls: Option<MeshId>) {
        self.hidden_head_mesh = skin;
        self.hidden_head_walls = walls;
        self.own_meshes.clear();
    }

    /// What's seen of whoever's eyes these are: their body, what they wear and what's in their hands. Any of it that comes right
    /// up to the eye isn't drawn, as nobody with both eyes open sees what's against one of them. Lasts till the head's set again.
    pub fn set_own_meshes(&mut self, meshes: impl IntoIterator<Item = MeshId>) {
        self.own_meshes = meshes.into_iter().collect();
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.targets = Targets::new(
            &self.device,
            inner_size(&self.config, self.scale),
            (self.config.width, self.config.height),
            &self.lighting_layout,
            &self.ao_layout,
            &self.decal_layout,
            &self.post_layout,
            &self.bloom_layout,
            &self.shadow_maps,
            &self.shadow_sampler,
            &self.lights,
        );
    }

    /// Hands a removed mesh's stretch of the pool back. Compacting the pool instead meant copying and uploading all of
    /// it (tens of megabytes) in one frame, which stalled for a few hundred milliseconds.
    fn free_range(&mut self, range: [u32; 4]) {
        if range[1] == 0 && range[3] == 0 {
            return;
        }
        self.free_ranges.push(range);
        // stretches that sit end to end in both buffers join up, so the list doesn't fill with slivers
        if self.free_ranges.len() >= 256 && self.free_ranges.len().is_power_of_two() {
            self.free_ranges.sort_unstable();
            let mut joined: Vec<[u32; 4]> = Vec::with_capacity(self.free_ranges.len());
            for range in self.free_ranges.drain(..) {
                match joined.last_mut() {
                    Some(last) if last[0] + last[1] == range[0] && last[2] + last[3] == range[2] => {
                        last[1] += range[1];
                        last[3] += range[3];
                    }
                    _ => joined.push(range),
                }
            }
            self.free_ranges = joined;
        }
    }

    /// The smallest free stretch that holds `vertices` and `indices`, with what's left over given back.
    fn take_free_range(&mut self, vertices: u32, indices: u32) -> Option<[u32; 2]> {
        let at = self
            .free_ranges
            .iter()
            .enumerate()
            .filter(|(_, r)| r[1] >= vertices && r[3] >= indices)
            .min_by_key(|(_, r)| r[1] as u64 + r[3] as u64)?
            .0;
        let [base, v, first, i] = self.free_ranges.swap_remove(at);
        if v > vertices || i > indices {
            self.free_ranges.push([base + vertices, v - vertices, first + indices, i - indices]);
        }
        Some([base, first])
    }

    /// A mesh that can be had back with `mesh_data`, which keeps it in main memory as well.
    pub fn create_mesh(&mut self, data: &MeshData) -> MeshId {
        let id = self.create_scenery(data);
        self.meshes[id.index()].as_mut().unwrap().kept = Some(Box::new(data.clone()));
        id
    }

    /// One that can't, and is only on the card.
    pub fn create_scenery(&mut self, data: &MeshData) -> MeshId {
        let storage = self.room(data.vertices.len() as u32, data.indices.len() as u32);
        if let MeshStorage::Pooled { base_vertex, first_index, vertex_count, index_count: index_count @ 1.. } = storage {
            self.queue.write_buffer(&self.pool_vertices.buffer, base_vertex as u64 * VERTEX_SIZE, bytemuck::cast_slice(&data.vertices));
            self.queue.write_buffer(&self.pool_indices.buffer, first_index as u64 * INDEX_SIZE, bytemuck::cast_slice(&data.indices));
            self.hand_over(vertex_count as u64 * VERTEX_SIZE + index_count as u64 * INDEX_SIZE);
        }
        self.keep(GpuMesh { storage, kept: None, transparent: is_transparent(data), refs: 1, bounds: mesh_bounds(data), hung: bone_boxes(Some(&[]), &data.vertices) })
    }

    /// Finds room for meshes without waiting for them to get there: none's to be drawn until it's been sent. There's room for all of
    /// them before there's a way to any: whoever held one while the pool was made bigger for the next would have it wait for them for ever.
    pub fn find_room(&mut self, meshes: &[PackedMesh]) -> (Vec<MeshId>, Vec<Sending>) {
        let found: Vec<(MeshId, [u64; 2])> = meshes
            .iter()
            .map(|mesh| {
                let storage = self.room(mesh.data.vertices.len() as u32, mesh.data.indices.len() as u32);
                let MeshStorage::Pooled { base_vertex, first_index, .. } = storage else { unreachable!("room's only ever in the pool") };
                let id = self.keep(GpuMesh { storage, kept: None, transparent: mesh.transparent, refs: 1, bounds: mesh.bounds, hung: mesh.hung.clone() });
                (id, [base_vertex as u64 * VERTEX_SIZE, first_index as u64 * INDEX_SIZE])
            })
            .collect();
        let sending = |(id, [vertices, indices]): (MeshId, [u64; 2])| {
            let way = Sending {
                queue: self.queue.clone(),
                vertices: (self.pool_vertices.buffer.clone(), vertices),
                indices: (self.pool_indices.buffer.clone(), indices),
                _under_way: self.sending.clone(),
            };
            (id, way)
        };
        found.into_iter().map(sending).unzip()
    }

    /// Room in the pool for so many, which is made bigger if there's none left in it.
    fn room(&mut self, vertices: u32, indices: u32) -> MeshStorage {
        if vertices == 0 || indices == 0 {
            return MeshStorage::Pooled { base_vertex: 0, vertex_count: 0, first_index: 0, index_count: 0 };
        }
        let [base, first] = self.take_free_range(vertices, indices).unwrap_or_else(|| {
            let at = self.pool_used;
            self.pool_used = [at[0] + vertices, at[1] + indices];
            self.hold_pool(self.pool_used.map(u64::from).map(u64::next_power_of_two));
            at
        });
        MeshStorage::Pooled { base_vertex: base as i32, vertex_count: vertices, first_index: first, index_count: indices }
    }

    /// Notes that so many more bytes are on their way, and hands over what there is once it's a lot. Till then it's in main memory as
    /// well, and with nothing handed over before the first frame that was a shop's worth of it.
    fn hand_over(&mut self, bytes: u64) {
        const A_LOT: u64 = 32 << 20;
        self.unsent += bytes;
        if self.unsent > A_LOT {
            self.unsent = 0;
            let _ = self.device.poll(wgpu::PollType::WaitForSubmissionIndex(self.queue.submit([])));
        }
    }

    /// Has the pool hold as many vertices and indices as `most`, if what's given out of it wouldn't go in it as it is.
    fn hold_pool(&mut self, most: [u64; 2]) {
        let [vertices, indices] = self.pool_used.map(u64::from);
        if vertices * VERTEX_SIZE <= self.pool_vertices.buffer.size() && indices * INDEX_SIZE <= self.pool_indices.buffer.size() {
            return;
        }
        // whatever's on its way to the old ones has to be in them before they're copied: a few at once at most, each a few MB
        while Arc::strong_count(&self.sending) > 1 {
            std::thread::yield_now();
        }
        self.pool_vertices.hold(&self.device, &self.queue, most[0] * VERTEX_SIZE);
        self.pool_indices.hold(&self.device, &self.queue, most[1] * INDEX_SIZE);
    }

    /// Makes room for half as much again as there is now, so that what's made in play doesn't have it all moved to somewhere bigger.
    /// A big world's mostly scenery, which play makes no more of: a million and a half corners are enough for people and
    /// what comes off them.
    pub fn make_room(&mut self) {
        const MOST: u64 = 1_500_000;
        let [vertices, indices] = self.pool_used.map(u64::from);
        while Arc::strong_count(&self.sending) > 1 {
            std::thread::yield_now();
        }
        self.pool_vertices.hold(&self.device, &self.queue, (vertices + (vertices / 2).min(MOST)) * VERTEX_SIZE);
        self.pool_indices.hold(&self.device, &self.queue, (indices + (indices / 2).min(3 * MOST)) * INDEX_SIZE);
    }

    /// How many bytes of the card's memory meshes have been given out of the pool.
    pub fn pooled(&self) -> u64 {
        self.pool_used[0] as u64 * VERTEX_SIZE + self.pool_used[1] as u64 * INDEX_SIZE
    }

    pub fn maker(&self) -> MeshMaker {
        MeshMaker(self.device.clone())
    }

    /// Takes in a mesh that's been made already.
    pub fn place_mesh(&mut self, made: MadeMesh) -> MeshId {
        self.keep(made.0)
    }

    fn keep(&mut self, mesh: GpuMesh) -> MeshId {
        if let Some(slot) = self.free_meshes.pop() {
            self.meshes[slot as usize] = Some(mesh);
            return MeshId(slot);
        }
        self.meshes.push(Some(mesh));
        MeshId(self.meshes.len() as u32 - 1)
    }

    pub fn create_shared_mesh(&mut self, key: u64, build: impl FnOnce() -> MeshData) -> MeshId {
        self.shared(key, |renderer| renderer.create_mesh(&build()))
    }

    /// See `create_scenery`.
    pub fn create_shared_scenery(&mut self, key: u64, build: impl FnOnce() -> MeshData) -> MeshId {
        self.shared(key, |renderer| renderer.create_scenery(&build()))
    }

    fn shared(&mut self, key: u64, create: impl FnOnce(&mut Self) -> MeshId) -> MeshId {
        if let Some(&id) = self.shared_meshes.get(&key) {
            if let Some(Some(mesh)) = self.meshes.get_mut(id.0 as usize) {
                mesh.refs += 1;
                return id;
            }
        }
        let id = create(self);
        self.shared_meshes.insert(key, id);
        self.mesh_keys.insert(id, key);
        id
    }

    /// A mesh's geometry, if it was made to be had back and has never been replaced with `update_mesh`.
    pub fn mesh_data(&self, id: MeshId) -> Option<MeshData> {
        self.meshes.get(id.index())?.as_ref()?.kept.as_deref().cloned()
    }

    /// Sets the bones a skinned mesh hangs from this frame: its vertices are drawn at
    /// `bones[a] * position` blended with `bones[b] * position` by their weight (see
    /// `MeshData::add_skinned_vertex`), so a deforming mesh needn't be uploaded every frame.
    pub fn set_bones(&mut self, id: MeshId, bones: Vec<Mat4>) {
        match self.skins.iter_mut().find(|s| s.0 == id) {
            Some(skin) => skin.1 = bones,
            None => self.skins.push((id, bones)),
        }
    }

    /// Draws `mesh`, a person's skin or something they wear, with the blood that's on `who` (1 to 1023).
    pub fn set_film(&mut self, mesh: MeshId, who: u32) {
        self.films.wear(mesh, who);
    }

    /// Replaces one block of the blood that's on `who`: `block` is where it is in their standing frame, in blocks of
    /// `FILM_CELLS` cells `FILM_CELL` wide.
    pub fn write_film(&mut self, who: u32, block: IVec3, corners: &FilmBlock) {
        self.films.write(&self.queue, who, block, corners);
    }

    /// Replaces a mesh's geometry in place, e.g. after denting it or skinning a moving person.
    pub fn update_mesh(&mut self, id: MeshId, data: &MeshData) {
        let Some(Some(mesh)) = self.meshes.get_mut(id.0 as usize) else { return };
        mesh.kept = None;
        mesh.transparent = is_transparent(data);
        mesh.bounds = mesh_bounds(data);
        mesh.hung = bone_boxes(Some(&[]), &data.vertices);
        let v_bytes = bytemuck::cast_slice(&data.vertices);
        let i_bytes = bytemuck::cast_slice(&data.indices);
        let mut freed = None;
        match &mut mesh.storage {
            MeshStorage::Standalone { vertices, indices, index_count } => {
                vertices.write(&self.device, &self.queue, v_bytes);
                indices.write(&self.device, &self.queue, i_bytes);
                *index_count = data.indices.len() as u32;
            }
            MeshStorage::Pooled { base_vertex, vertex_count, first_index, index_count } => {
                let range = [*base_vertex as u32, *vertex_count, *first_index, *index_count];
                freed = Some(range);
                let mut vertices = GrowBuffer::new(&self.device, wgpu::BufferUsages::VERTEX, (v_bytes.len() as u64).max(64).next_power_of_two());
                let mut indices = GrowBuffer::new(&self.device, wgpu::BufferUsages::INDEX, (i_bytes.len() as u64).max(64).next_power_of_two());
                vertices.write(&self.device, &self.queue, v_bytes);
                indices.write(&self.device, &self.queue, i_bytes);
                mesh.storage = MeshStorage::Standalone { vertices, indices, index_count: data.indices.len() as u32 };
            }
        }
        if let Some(range) = freed {
            self.free_range(range);
        }
    }

    /// Gives a mesh of its own (not one that's shared) another shape altogether, among the others still, so that it's drawn with them.
    pub fn remake_mesh(&mut self, id: MeshId, data: &MeshData) {
        if !self.meshes.get(id.0 as usize).is_some_and(|mesh| mesh.as_ref().is_some_and(|mesh| mesh.refs == 1)) {
            return;
        }
        let made = self.create_mesh(data);
        self.meshes.swap(id.0 as usize, made.0 as usize);
        self.remove_mesh(made);
    }

    /// Leaves some of a mesh's triangles out from now on, by giving each all its corners the same.
    pub fn blank_triangles(&mut self, id: MeshId, indices: std::ops::Range<usize>) {
        let Some(Some(mesh)) = self.meshes.get_mut(id.0 as usize).filter(|_| !indices.is_empty()) else { return };
        if let Some(kept) = mesh.kept.as_mut().and_then(|kept| kept.indices.get_mut(indices.clone())) {
            kept.fill(0);
        }
        let nothing = vec![0u32; indices.len()];
        match &mesh.storage {
            MeshStorage::Standalone { indices: buffer, index_count, .. } if indices.end <= *index_count as usize => {
                self.queue.write_buffer(&buffer.buffer, (indices.start * 4) as u64, bytemuck::cast_slice(&nothing));
            }
            MeshStorage::Pooled { first_index, index_count, .. } if indices.end <= *index_count as usize => {
                let from = *first_index as usize + indices.start;
                self.queue.write_buffer(&self.pool_indices.buffer, (from * 4) as u64, bytemuck::cast_slice(&nothing));
            }
            _ => {}
        }
    }

    /// Draws one that's been made already in a mesh's place.
    pub fn replace_mesh(&mut self, id: MeshId, made: MadeMesh) {
        let Some(Some(mesh)) = self.meshes.get_mut(id.0 as usize) else { return };
        let old = std::mem::replace(mesh, GpuMesh { refs: mesh.refs, ..made.0 });
        if let MeshStorage::Pooled { base_vertex, vertex_count, first_index, index_count } = old.storage {
            self.free_range([base_vertex as u32, vertex_count, first_index, index_count]);
        }
    }

    /// Writes some of a mesh's vertices again from `first` on, where nothing else of it has changed: its triangles
    /// and the rest of its vertices stay as they were.
    pub fn update_vertices(&mut self, id: MeshId, first: usize, vertices: &[Vertex]) {
        let Some(Some(mesh)) = self.meshes.get_mut(id.0 as usize).filter(|_| !vertices.is_empty()) else { return };
        // the vertices these replace aren't kept, so the boxes only grow: they still hold everything
        mesh.hung = bone_boxes(mesh.hung.as_deref(), vertices);
        if let Some(kept) = mesh.kept.as_mut().and_then(|kept| kept.vertices.get_mut(first..first + vertices.len())) {
            kept.copy_from_slice(vertices);
        }
        let size = std::mem::size_of::<Vertex>();
        match &mesh.storage {
            MeshStorage::Standalone { vertices: buffer, .. } => {
                if ((first + vertices.len()) * size) as u64 <= buffer.buffer.size() {
                    self.queue.write_buffer(&buffer.buffer, (first * size) as u64, bytemuck::cast_slice(vertices));
                }
            }
            MeshStorage::Pooled { base_vertex, vertex_count, .. } => {
                if first + vertices.len() <= *vertex_count as usize {
                    let at = *base_vertex as usize + first;
                    self.queue.write_buffer(&self.pool_vertices.buffer, (at * size) as u64, bytemuck::cast_slice(vertices));
                }
            }
        }
    }

    /// Adds the insides that cut flesh shows for one build of body. A `DrawItem::anatomy` names it by what's returned.
    pub fn add_anatomy(&mut self, anatomy: &Anatomy) -> u32 {
        self.anatomies.push(anatomy_bind_group(&self.device, &self.anatomy_layout, anatomy));
        self.anatomies.len() as u32 - 1
    }

    /// How many pictures there are to print on things, the letters the screen's written in included.
    pub fn prints(&self) -> u32 {
        self.prints.count()
    }

    /// Forgets every picture but the letters, once nothing that has one's left. A shop has 519, and there's only room for 2,048: the
    /// third time the game was started again it stopped.
    pub fn forget_prints(&mut self) {
        self.prints.forget(letter_prints().len() as u32);
    }

    /// Adds pictures for `Surface::Print` to show, and gives the first one's number; the rest follow it.
    pub fn add_prints(&mut self, prints: &[Print]) -> u32 {
        // a few at a time, for what's on its way to be handed over between them
        let first = self.prints.count();
        for prints in prints.chunks(64) {
            self.prints.add(&self.device, &self.queue, prints);
            self.hand_over(prints.len() as u64 * Prints::BYTES);
        }
        let sky_view = self.sky_texture.create_view(&Default::default());
        self.globals_bind = globals_bind_group(&self.device, &self.globals_layout, &self.globals, &self.bones.buffer, &self.films, &self.noise, &sky_view, &self.prints);
        first
    }

    pub fn remove_mesh(&mut self, id: MeshId) {
        self.skins.retain(|s| s.0 != id);
        self.films.remove(&self.queue, id);
        let Some(slot) = self.meshes.get_mut(id.0 as usize) else { return };
        let Some(mesh) = slot.as_mut() else { return };
        if mesh.refs > 1 {
            mesh.refs -= 1;
            return;
        }
        if self.hidden_head_mesh == Some(id) {
            self.hidden_head_mesh = None;
        }
        if self.hidden_head_walls == Some(id) {
            self.hidden_head_walls = None;
        }
        if let Some(GpuMesh { storage: MeshStorage::Pooled { base_vertex, vertex_count, first_index, index_count }, .. }) = slot.take() {
            self.free_range([base_vertex as u32, vertex_count, first_index, index_count]);
        }
        self.free_meshes.push(id.0);
        if let Some(key) = self.mesh_keys.remove(&id) {
            self.shared_meshes.remove(&key);
        }
        if self.meshes.iter().all(Option::is_none) {
            self.pool_used = [0; 2];
            self.free_ranges.clear();
            self.shared_meshes.clear();
            self.mesh_keys.clear();
        }
    }

    pub fn render(&mut self, frame: &Frame) {
        let asked = std::time::Instant::now();
        let output = match self.surface.get_current_texture() {
            Ok(output) => output,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };
        self.waiting += asked.elapsed().as_secs_f32();
        let picking = std::time::Instant::now();
        let dt = self.last_frame_time.replace(frame.time).map_or(0.0, |before| (frame.time - before).clamp(0.0, 0.1));
        let camera_jump = self.last_camera_pos.replace(frame.camera.position).is_none_or(|before| before.distance(frame.camera.position) > 3.0);
        let adapt = if camera_jump { 1.0 } else { 1.0 - (-dt).exp() };
        let sunlight = frame.sun.color * frame.sun.intensity;
        let direction = frame.sun.direction.normalize();
        let direction_changed = self.sky_direction.dot(direction) < (0.2_f32.to_radians()).cos();
        if direction_changed || self.sky_sunlight != sunlight {
            self.sky = Sky::new(frame.sun.direction, sunlight);
            self.sky_direction = direction;
            self.sky_sunlight = sunlight;
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.sky_texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                bytemuck::cast_slice(&self.sky.texels),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(sky::WIDTH * 8), rows_per_image: Some(sky::HEIGHT) },
                wgpu::Extent3d { width: sky::WIDTH, height: sky::HEIGHT, depth_or_array_layers: 1 },
            );
        }
        let swapchain_view = output.texture.create_view(&Default::default());

        let (inner_width, inner_height) = inner_size(&self.config, self.scale);
        let sight = frustum_planes(frame.camera.projection(inner_width as f32 / inner_height as f32) * frame.camera.view());
        let rooms = rooms_in_sight(frame, &sight);
        let eye_room = room_of_the_eye(&rooms, frame.camera.position);
        // under lamps the sun's shadows only show through the doors, but what stands under the ceiling shades the floor
        let order: &[usize] = if eye_room.is_some() { &[3, 2, 3, 1, 3, 2, 3, 0] } else { &SHADOW_ORDER };
        let shadow_due = order[self.shadow_drawn % order.len()];
        self.shadow_drawn += 1;
        // the close map goes with the near cascade, the one it gives way to
        let due: [bool; SHADOW_LAYERS] = std::array::from_fn(|map| self.cascaded_shadows_enabled && (self.screenshot.is_some() || shadow_due == map || (map == CLOSE_MAP && shadow_due == 2)));
        let camera = frame.camera;
        for map in 0..SHADOW_CASCADES {
            if due[map] {
                let center = camera.position + camera.forward() * SHADOW_AHEAD[map];
                self.shadow_view_proj[map] = shadow_matrix(center, frame.sun.direction, SHADOW_RADII[map]);
            }
        }
        if due[3] {
            self.shadow_view_proj[3] = overhead_shadow_matrix(camera.position, eye_room.map(|k| rooms[k].room.hung));
        }
        if due[CLOSE_MAP] {
            self.shadow_view_proj[CLOSE_MAP] = shadow_matrix(camera.position + camera.forward() * CLOSE_AHEAD, frame.sun.direction, CLOSE_RADIUS);
        }
        let view_proj = self.upload_frame(frame, adapt, &rooms, eye_room);
        let eye = frame.camera.position;
        // for each skinned mesh, by its id, its place in `skins` plus one; for each of those, where its bones start in
        // the buffer of them all, plus one, and the ball it's within as they hang now
        let mut skin_of = vec![0; self.meshes.len()];
        let mut skin_first = Vec::with_capacity(self.skins.len());
        let mut skin_bounds = Vec::with_capacity(self.skins.len());
        let mut bones = 0;
        for (k, (id, skin)) in self.skins.iter().enumerate() {
            if let Some(slot) = skin_of.get_mut(id.0 as usize) {
                *slot = k + 1;
            }
            skin_first.push(bones as f32 + 1.0);
            skin_bounds.push(self.meshes.get(id.0 as usize).and_then(Option::as_ref).and_then(|mesh| hung_bounds(mesh.hung.as_deref()?, skin)));
            bones += skin.len();
        }
        // whose blood each mesh is drawn with, and what of it whoever's eyes these are doesn't see
        let mut seen_as: Vec<f32> = self.films.by_mesh(self.meshes.len()).into_iter().map(|film| 2.0 * film as f32).collect();
        for (mesh, how) in self.hidden_head_mesh.iter().chain(&self.hidden_head_walls).map(|m| (m, 1.0)).chain(self.own_meshes.iter().enumerate().filter(|(k, m)| !self.own_meshes[..*k].contains(m)).map(|(_, m)| (m, 0.5))) {
            seen_as.get_mut(mesh.index()).into_iter().for_each(|w| *w += how);
        }
        let cam_planes = frustum_planes(view_proj);
        let shadow_planes = self.shadow_view_proj.map(frustum_planes);

        // which passes each thing is in: too small to see from here, or out of sight, and it's in none
        let passes: Vec<(bool, [bool; SHADOW_LAYERS], bool)> = frame
            .items
            .par_iter()
            .with_min_len(256)
            .map(|item| {
                let Some(Some(mesh)) = self.meshes.get(item.mesh.0 as usize) else { return (false, [false; SHADOW_LAYERS], false) };
                if mesh.storage.is_empty() {
                    return (false, [false; SHADOW_LAYERS], false);
                }
                // skinned meshes go wherever their bones are, so their bounds at rest say nothing of where they are: that's
                // found from the bones, and one hanging from bones it hasn't been given is drawn wherever it is
                let slot = skin_of[item.mesh.0 as usize];
                let bounds = match slot {
                    0 if item.hangs.is_some() => (mesh.bounds.0, mesh.bounds.1 + REACHES),
                    0 => mesh.bounds,
                    k => match skin_bounds[k - 1] {
                        Some(bounds) => bounds,
                        None => {
                            let shades = std::array::from_fn(|map| due[map] && !mesh.transparent && (map != 3 || mesh.bounds.1 > 0.2));
                            return (true, shades, mesh.transparent);
                        }
                    },
                };
                let (center, radius) = world_bounds(&item.transform, bounds);
                let distance = center.distance(eye);
                let inside = |planes: &[Vec4; 6]| planes.iter().all(|p| p.truncate().dot(center) + p.w >= -radius);
                // and the ball round where its bones could put it says nothing of its size: none are left out for being
                // small, or a glove would go from a hand that's still drawn, and the overhead map takes them by their size
                // at rest
                let skinned = slot > 0;
                let seen = (skinned || radius > distance * SMALLEST_SEEN) && inside(&cam_planes);
                let solid = !mesh.transparent && (skinned || radius > distance * SMALLEST_SHADOW);
                let big = if skinned { mesh.bounds.1 } else { radius } > 0.2;
                let shades = std::array::from_fn(|map| due[map] && solid && (map != 3 || big) && inside(&shadow_planes[map]));
                (seen, shades, mesh.transparent)
            })
            .collect();
        // each pass's things as where they are in `frame.items`, with what they're sorted by worked out once: sorting
        // the items themselves moved them 128 bytes at a time and worked a distance out at every comparison. The index
        // ends each key, so things that tie keep the order they came in, as a stable sort would
        let mut shadow_order: [Vec<(MeshId, u32)>; SHADOW_LAYERS] = std::array::from_fn(|_| Vec::new());
        let mut cam_order: Vec<u128> = Vec::new();
        let mut glass = Vec::new();
        // anything with anatomy (people's skin and pieces of them) last, drawn two-sided and a build at a time,
        // and the rest nearest first, in steps, so what's behind a wall is never shaded: every pixel of it
        // would cost as much as one that's seen. Which anatomy (none first), the step, the mesh and the index are
        // 32 bits each of one number, so a comparison is one comparison
        let shell = |item: &DrawItem| (item.transform.w_axis.truncate().distance(eye) * 0.4) as u32;
        let built = |key: u128| (key >> 96) as u32;
        let mesh_of = |key: u128| MeshId((key >> 32) as u32);
        for (index, (item, (seen, shades, transparent))) in frame.items.iter().zip(passes).enumerate() {
            let index = index as u32;
            match (seen, transparent) {
                (true, true) => glass.push(index),
                (true, false) => {
                    let anatomy = item.anatomy.map_or(0, |a| a.1 + 1);
                    cam_order.push((anatomy as u128) << 96 | (shell(item) as u128) << 64 | (item.mesh.0 as u128) << 32 | index as u128);
                }
                _ => {}
            }
            for map in 0..SHADOW_LAYERS {
                if shades[map] {
                    shadow_order[map].push((item.mesh, index));
                }
            }
        }
        for order in &mut shadow_order {
            order.sort_unstable();
        }
        cam_order.sort_unstable();
        let skin_from = cam_order.partition_point(|&key| built(key) == 0);
        let item = |index: u32| &frame.items[index as usize];
        // transparent stuff blends back to front
        let away = |index: &u32| item(*index).transform.w_axis.truncate().distance_squared(eye);
        glass.sort_by(|a, b| away(b).total_cmp(&away(a)));
        // those with bones of their own come after every mesh's
        let first_bone = |item: &DrawItem| match (item.hangs, skin_of.get(item.mesh.0 as usize)) {
            (Some(first), _) => (bones as u32 + first) as f32 + 1.0,
            (None, Some(&k)) if k > 0 => skin_first[k - 1],
            _ => 0.0,
        };
        let sending = std::time::Instant::now();
        let drawn: Vec<(u32, f32)> = shadow_order
            .iter()
            .enumerate()
            .flat_map(|(map, order)| order.iter().map(move |&(_, index)| (index, map as f32)))
            .chain(cam_order.iter().map(|&key| (key as u32, seen_as[mesh_of(key).index()])))
            .chain(glass.iter().map(|&index| (index, 0.0)))
            .collect();
        let instances: Vec<Instance> = drawn
            .par_iter()
            .with_min_len(1024)
            .map(|&(index, map)| {
                let i = item(index);
                Instance {
                    model: i.transform,
                    // w: how much it's scaled up, so the pattern on it isn't
                    detail: i.detail_origin.extend(i.transform.x_axis.truncate().length()),
                    // z: where its bones start, plus one, if it's skinned; w: which shadow map it's drawn into, or in the cam pass 1.0
                    // for head-clip, twice whose blood it's drawn with, and a half if it's whoever's eyes these are's own
                    anatomy: i.anatomy.map_or(Vec4::ZERO, |(scale, _)| Vec4::new(1.0, 1.0 / scale, 0.0, 0.0)) + Vec4::new(0.0, 0.0, first_bone(i), map),
                    // people have no cracks, so their skin's values go in the same slot
                    crack_front: if i.anatomy.is_some() || i.hangs.is_some() { i.skin } else { i.crack_front },
                }
            })
            .collect();
        self.instances.write(&self.device, &self.queue, bytemuck::cast_slice(&instances));
        let all: Vec<Mat4> = self.skins.iter().flat_map(|s| s.1.iter()).chain(frame.bones).copied().chain([Mat4::ZERO]).collect();
        let size = self.bones.buffer.size();
        self.bones.write(&self.device, &self.queue, bytemuck::cast_slice(&all));
        if self.bones.buffer.size() != size {
            let sky_view = self.sky_texture.create_view(&Default::default());
            self.globals_bind = globals_bind_group(&self.device, &self.globals_layout, &self.globals, &self.bones.buffer, &self.films, &self.noise, &sky_view, &self.prints);
        }
        let mut shadow_base = 0;
        let shadow_batches: [_; SHADOW_LAYERS] = shadow_order.each_ref().map(|order| {
            let batches = batch_by_mesh(order.iter().map(|o| o.0), shadow_base);
            shadow_base += order.len() as u32;
            batches
        });
        let shadows = shadow_base;
        let cam_batches = batch_by_mesh(cam_order[..skin_from].iter().map(|&key| mesh_of(key)), shadows);
        let glass_base = shadows + cam_order.len() as u32;
        let glass_batches: Vec<(MeshId, std::ops::Range<u32>)> = glass
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                let index = glass_base + k as u32;
                (item(i).mesh, index..index + 1)
            })
            .collect();

        let mut commands = Vec::new();
        let shadow_batches = shadow_batches.map(|b| self.runs(&b, &mut commands));
        let shadow_commands = commands.len();
        let shadow_runs = self.singles(shadow_batches.iter().enumerate().filter(|&(map, _)| due[map]).flat_map(|(_, runs)| runs));
        let cam_batches = self.runs(&cam_batches, &mut commands);
        let mut skin_groups = Vec::new();
        let mut first = skin_from;
        for group in cam_order[skin_from..].chunk_by(|&a, &b| built(a) == built(b)) {
            let batches = batch_by_mesh(group.iter().map(|&key| mesh_of(key)), shadows + first as u32);
            skin_groups.push((built(group[0]) - 1, self.runs(&batches, &mut commands)));
            first += group.len();
        }
        let glass_runs: Vec<Run> = glass_batches.iter().cloned().map(Run::Single).collect();
        let cam_runs = self.singles(cam_batches.iter().chain(skin_groups.iter().flat_map(|(_, runs)| runs)).chain(&glass_runs));
        if let Some(indirect) = &mut self.indirect {
            let mut bytes = Vec::with_capacity(std::mem::size_of_val(commands.as_slice()));
            for command in &commands {
                bytes.extend_from_slice(command.as_bytes());
            }
            indirect.write(&self.device, &self.queue, &bytes);
        }

        let sums = |range: std::ops::Range<usize>| commands[range].iter().fold((0, 0), |(copies, triangles), c| (copies + c.instance_count, triangles + c.instance_count as u64 * (c.index_count / 3) as u64));
        self.drew = Drew { things: frame.items.len() as u32, ..Default::default() };
        for (k, (runs, range)) in [(cam_runs, shadow_commands..commands.len()), (shadow_runs, 0..shadow_commands)].into_iter().enumerate() {
            let (copies, triangles) = sums(range.clone());
            (self.drew.commands[k], self.drew.copies[k], self.drew.triangles[k]) = (range.len() as u32 + runs.0, copies + runs.1, triangles + runs.2);
        }
        let writing = std::time::Instant::now();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.films.send(&self.device, &mut encoder);
        let mut asked_for = false;
        if let Some(times) = &self.gpu_times {
            encoder.clear_buffer(&times.resolve, 0, None);
        }
        for (map, batches) in shadow_batches.iter().enumerate().filter(|&(map, _)| due[map]) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(clear_depth(&self.shadow_views[map])),
                timestamp_writes: self.timestamp_writes(if map == CLOSE_MAP { 24 } else { map }),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.shadow_pipeline);
            self.draw_runs(&mut pass, batches);
        }
        {
            let t = &self.targets;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gbuffer"),
                color_attachments: &[clear_color(&t.albedo), clear_color(&t.normal), clear_color(&t.material)],
                depth_stencil_attachment: Some(clear_depth(&t.depth)),
                timestamp_writes: self.timestamp_writes(4),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.gbuffer_pipeline);
            pass.set_bind_group(1, &self.anatomies[0], &[]);
            self.draw_runs(&mut pass, &cam_batches);
            pass.set_pipeline(&self.skin_pipeline);
            for (anatomy, runs) in &skin_groups {
                pass.set_bind_group(1, &self.anatomies[*anatomy as usize], &[]);
                self.draw_runs(&mut pass, runs);
            }
        }
        {
            // the marks, painted on what they're on, and then how much blood there is on it, which the lighting draws; that
            // starts from nothing every frame, whether or not there's any
            let t = &self.targets;
            let (marks, all) = (self.marks_drawn, self.decals_drawn);
            let blood = Some(wgpu::RenderPassColorAttachment { view: &t.blood, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } });
            let passes: [(_, &[_], _, _, _); 2] = [
                ("decals", &[load_color(&t.albedo), load_color(&t.material)], 5, &self.decal_pipeline, 0..marks),
                ("blood", &[blood], 26, &self.blood_pipeline, marks..all),
            ];
            for (label, color_attachments, time, pipeline, drawn) in passes {
                if drawn.is_empty() && label == "decals" {
                    continue;
                }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments,
                    depth_stencil_attachment: None,
                    timestamp_writes: self.timestamp_writes(time),
                    occlusion_query_set: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.globals_bind, &[]);
                pass.set_bind_group(1, &t.decal_bind, &[]);
                pass.set_vertex_buffer(0, self.decal_cube.vertices.slice(..));
                pass.set_vertex_buffer(1, self.decal_instances.buffer.slice(..));
                pass.set_index_buffer(self.decal_cube.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.decal_cube.index_count, 0, drawn);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ao"),
                color_attachments: &[clear_color(&self.targets.ao)],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(6),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.ao_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.ao_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ao blur"),
                color_attachments: &[clear_color(&self.targets.ao_blurred)],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(7),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.ao_blur_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.ao_blur_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lighting"),
                color_attachments: &[clear_color(&self.targets.hdr)],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(8),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.lighting_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.lighting_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        if !glass_batches.is_empty() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glass"),
                color_attachments: &[load_color(&self.targets.hdr)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth,
                    depth_ops: None,
                    stencil_ops: None,
                }),
                timestamp_writes: self.timestamp_writes(9),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.glass_pipeline);
            pass.set_bind_group(1, &self.glass_bind, &[]);
            self.draw_batches(&mut pass, &glass_batches);
        }
        if self.particles_enabled && !frame.particles.is_empty() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("particles"),
                color_attachments: &[load_color(&self.targets.hdr)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth,
                    depth_ops: None,
                    stencil_ops: None,
                }),
                timestamp_writes: self.timestamp_writes(10),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.particle_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.decal_bind, &[]);
            pass.set_vertex_buffer(0, self.particle_instances.buffer.slice(..));
            pass.draw(0..6, 0..frame.particles.len() as u32);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("history"),
                color_attachments: &[clear_color(&self.targets.history)],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(11),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.history_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.history_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        for level in 0..BLOOM_LEVELS {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom down"),
                color_attachments: &[clear_color(&self.targets.bloom[level])],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(12 + level),
                occlusion_query_set: None,
            });
            pass.set_pipeline(if level == 0 { &self.bloom_first_pipeline } else { &self.bloom_down_pipeline });
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.bloom_down_bind[level], &[]);
            pass.draw(0..3, 0..1);
        }
        if self.adaptive_exposure_enabled {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("meter rows"),
                color_attachments: &[clear_color(&self.targets.meter_rows)],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(25),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.meter_rows_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.meter_rows_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        if self.adaptive_exposure_enabled {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("meter"),
                color_attachments: &[load_color(&self.targets.meter)],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(17),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.meter_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.meter_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        if self.bloom_enabled {
            for level in (0..BLOOM_LEVELS - 1).rev() {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom up"),
                    color_attachments: &[load_color(&self.targets.bloom[level])],
                    depth_stencil_attachment: None,
                    timestamp_writes: self.timestamp_writes(18 + level),
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.bloom_up_pipeline);
                pass.set_bind_group(0, &self.globals_bind, &[]);
                pass.set_bind_group(1, &self.targets.bloom_up_bind[level], &[]);
                pass.draw(0..3, 0..1);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[clear_color(&self.targets.ldr)],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(22),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.post_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.post_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fxaa"),
                color_attachments: &[clear_color(&swapchain_view)],
                depth_stencil_attachment: None,
                timestamp_writes: self.timestamp_writes(23),
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.fxaa_pipeline);
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(1, &self.targets.fxaa_bind, &[]);
            pass.draw(0..3, 0..1);
            if !frame.ui.is_empty() {
                pass.set_pipeline(&self.ui_pipeline);
                pass.set_vertex_buffer(0, self.ui_instances.buffer.slice(..));
                pass.draw(0..6, 0..frame.ui.len() as u32);
            }
        }

        let capture = self.screenshot.take().map(|path| (path, self.copy_to_buffer(&mut encoder, &output.texture)));
        if let Some(times) = &mut self.gpu_times {
            for pass in (0..GPU_PASS_COUNT).filter(|pass| times.written.get() & 1 << pass != 0) {
                let first = (pass * 2) as u32;
                encoder.resolve_query_set(&times.query_set, first..first + 2, &times.resolve, pass as u64 * wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT);
            }
            let written = times.written.replace(0);
            if let Some(reading) = times.readings.iter_mut().find(|r| r.state.load(Ordering::Acquire) == 0) {
                encoder.copy_buffer_to_buffer(&times.resolve, 0, &reading.buffer, 0, times.resolve.size());
                (reading.written, asked_for) = (written, true);
                reading.state.store(1, Ordering::Release);
            }
        }
        let handing_over = std::time::Instant::now();
        self.queue.submit(Some(encoder.finish()));
        self.unsent = 0;
        self.drew.picking = (sending - picking).as_secs_f32();
        self.drew.sending = (writing - sending).as_secs_f32();
        self.drew.writing = (handing_over - writing).as_secs_f32();
        self.drew.handing = handing_over.elapsed().as_secs_f32();
        self.read_gpu_times(asked_for);
        if let Some((path, (buffer, padded_row))) = capture {
            if let Err(e) = self.save_capture(&buffer, padded_row, &path) {
                eprintln!("screenshot {} failed: {e}", path.display());
            }
        }
        self.history_valid = true;
        let handing = std::time::Instant::now();
        output.present();
        self.waiting += handing.elapsed().as_secs_f32();
    }

    /// How long drawing has waited on the window since this was last asked, seconds (see `waiting`).
    pub fn waited(&mut self) -> f32 {
        std::mem::take(&mut self.waiting)
    }

    /// Has each pass timed on the card from now on, if it can.
    pub fn time_passes(&mut self) {
        if self.gpu_times.is_none() && self.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            self.gpu_times = Some(GpuTimes::new(&self.device, &self.queue));
        }
    }

    /// What each pass took on the card, ms, in the last frame there's word of, if they're timed. That's a frame or two ago.
    pub fn pass_times(&self) -> Option<[(&'static str, f32); GPU_PASS_COUNT]> {
        self.gpu_times.as_ref().map(|times| std::array::from_fn(|pass| (GPU_PASS_NAMES[pass], times.last[pass])))
    }

    /// What the last frame drew.
    pub fn drew(&self) -> Drew {
        self.drew
    }

    fn read_gpu_times(&mut self, asked_for: bool) {
        let Some(times) = &mut self.gpu_times else { return };
        if asked_for {
            for reading in times.readings.iter().filter(|r| r.state.load(Ordering::Acquire) == 1 && r.written != 0) {
                let state = reading.state.clone();
                state.store(3, Ordering::Release);
                reading.buffer.slice(..).map_async(wgpu::MapMode::Read, move |mapped| state.store(if mapped.is_ok() { 2 } else { 0 }, Ordering::Release));
            }
        }
        // waiting for this frame's would have the processor and the card take turns, which they don't in play
        let _ = self.device.poll(wgpu::PollType::Poll);
        let slot = (wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT / wgpu::QUERY_SIZE as u64) as usize;
        for reading in times.readings.iter_mut().filter(|r| r.state.load(Ordering::Acquire) == 2) {
            {
                let mapped = reading.buffer.slice(..).get_mapped_range();
                let values = bytemuck::cast_slice::<u8, u64>(&mapped);
                for pass in 0..GPU_PASS_COUNT {
                    let (begin, end) = (values[pass * slot], values[pass * slot + 1]);
                    let ran = reading.written & 1 << pass != 0 && end > begin;
                    times.last[pass] = if ran { ((end - begin) as f64 * times.timestamp_period as f64 / 1e6) as f32 } else { 0.0 };
                    times.sums[pass] += times.last[pass] as f64;
                }
            }
            reading.buffer.unmap();
            reading.state.store(0, Ordering::Release);
            times.frames += 1;
        }
        if times.frames >= 120 {
            let line = GPU_PASS_NAMES
                .iter()
                .zip(times.sums)
                .map(|(name, total)| format!("{name}={:.3}", total / times.frames as f64))
                .collect::<Vec<_>>()
                .join(" ");
            if times.says {
                println!("GLENGINE_GPU_TIMES {line}");
            }
            times.sums = [0.0; GPU_PASS_COUNT];
            times.frames = 0;
        }
    }

    /// Saves the next rendered frame as a BMP.
    pub fn screenshot(&mut self, path: impl Into<std::path::PathBuf>) {
        if !self.config.usage.contains(wgpu::TextureUsages::COPY_SRC) {
            eprintln!("this surface can't be read back, screenshots are unavailable");
            return;
        }
        self.screenshot = self.takes_pictures.then(|| path.into());
    }

    fn copy_to_buffer(&self, encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture) -> (wgpu::Buffer, u32) {
        let padded_row = (self.config.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screenshot"),
            size: (padded_row * self.config.height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded_row), rows_per_image: None },
            },
            texture.size(),
        );
        (buffer, padded_row)
    }

    fn save_capture(&self, buffer: &wgpu::Buffer, padded_row: u32, path: &std::path::Path) -> std::io::Result<()> {
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::Wait);
        let data = slice.get_mapped_range();

        let (w, h) = (self.config.width, self.config.height);
        let bgra = matches!(self.config.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut file = Vec::with_capacity(54 + (w * h * 4) as usize);
        file.extend_from_slice(b"BM");
        file.extend_from_slice(&(54 + w * h * 4).to_le_bytes());
        file.extend_from_slice(&[0; 4]);
        file.extend_from_slice(&54u32.to_le_bytes());
        file.extend_from_slice(&40u32.to_le_bytes());
        file.extend_from_slice(&(w as i32).to_le_bytes());
        // negative height = rows stored top-down
        file.extend_from_slice(&(-(h as i32)).to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&32u16.to_le_bytes());
        file.extend_from_slice(&[0; 24]);
        for row in data.chunks(padded_row as usize) {
            for px in row[..(w * 4) as usize].chunks(4) {
                let (r, g, b) = if bgra { (px[2], px[1], px[0]) } else { (px[0], px[1], px[2]) };
                file.extend_from_slice(&[b, g, r, 255]);
            }
        }
        std::fs::write(path, file)
    }

    /// Groups `batches` into runs out of the mesh pool, whose draws are added to `commands` for the card
    /// to read for itself, and the odd mesh with buffers of its own. Without that, each is drawn singly.
    fn runs(&self, batches: &[(MeshId, std::ops::Range<u32>)], commands: &mut Vec<wgpu::util::DrawIndexedIndirectArgs>) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for (id, range) in batches {
            let Some(Some(mesh)) = self.meshes.get(id.0 as usize) else { continue };
            let MeshStorage::Pooled { base_vertex, first_index, index_count, .. } = mesh.storage else {
                runs.push(Run::Single((*id, range.clone())));
                continue;
            };
            if self.indirect.is_none() {
                runs.push(Run::Single((*id, range.clone())));
                continue;
            }
            if index_count == 0 {
                continue;
            }
            let at = commands.len() as u32;
            commands.push(wgpu::util::DrawIndexedIndirectArgs { index_count, instance_count: range.end - range.start, first_index, base_vertex, first_instance: range.start });
            match runs.last_mut() {
                Some(Run::Pooled { count, .. }) => *count += 1,
                _ => runs.push(Run::Pooled { from: at, count: 1 }),
            }
        }
        runs
    }

    /// How many commands, copies and triangles there are in those of `runs` that are drawn singly.
    fn singles<'a>(&self, runs: impl Iterator<Item = &'a Run>) -> (u32, u32, u64) {
        runs.fold((0, 0, 0), |(commands, copies, triangles), run| {
            let Run::Single((id, range)) = run else { return (commands, copies, triangles) };
            let indices = match self.meshes.get(id.index()).and_then(Option::as_ref).map(|mesh| &mesh.storage) {
                Some(MeshStorage::Pooled { index_count, .. } | MeshStorage::Standalone { index_count, .. }) => *index_count,
                None => 0,
            };
            (commands + 1, copies + range.len() as u32, triangles + range.len() as u64 * (indices / 3) as u64)
        })
    }

    fn draw_runs(&self, pass: &mut wgpu::RenderPass, runs: &[Run]) {
        for run in runs {
            match (run, &self.indirect) {
                (Run::Pooled { from, count }, Some(indirect)) => {
                    pass.set_bind_group(0, &self.globals_bind, &[]);
                    pass.set_vertex_buffer(0, self.pool_vertices.buffer.slice(..));
                    pass.set_vertex_buffer(1, self.instances.buffer.slice(..));
                    pass.set_index_buffer(self.pool_indices.buffer.slice(..), wgpu::IndexFormat::Uint32);
                    let size = std::mem::size_of::<wgpu::util::DrawIndexedIndirectArgs>() as u64;
                    pass.multi_draw_indexed_indirect(&indirect.buffer, *from as u64 * size, *count);
                }
                (Run::Single(batch), _) => self.draw_batches(pass, std::slice::from_ref(batch)),
                _ => {}
            }
        }
    }

    fn timestamp_writes(&self, pass: usize) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.gpu_times.as_ref().map(|times| {
            times.written.set(times.written.get() | 1 << pass);
            wgpu::RenderPassTimestampWrites { query_set: &times.query_set, beginning_of_pass_write_index: Some((pass * 2) as u32), end_of_pass_write_index: Some((pass * 2 + 1) as u32) }
        })
    }

    fn draw_batches(&self, pass: &mut wgpu::RenderPass, batches: &[(MeshId, std::ops::Range<u32>)]) {
        pass.set_bind_group(0, &self.globals_bind, &[]);
        pass.set_vertex_buffer(1, self.instances.buffer.slice(..));
        let mut pooled_bound = false;
        for (id, range) in batches {
            let Some(Some(mesh)) = self.meshes.get(id.0 as usize) else { continue };
            match &mesh.storage {
                MeshStorage::Pooled { base_vertex, first_index, index_count, .. } => {
                    if *index_count == 0 {
                        continue;
                    }
                    if !pooled_bound {
                        pass.set_vertex_buffer(0, self.pool_vertices.buffer.slice(..));
                        pass.set_index_buffer(self.pool_indices.buffer.slice(..), wgpu::IndexFormat::Uint32);
                        pooled_bound = true;
                    }
                    pass.draw_indexed(*first_index..*first_index + *index_count, *base_vertex, range.clone());
                }
                MeshStorage::Standalone { vertices, indices, index_count } => {
                    if *index_count == 0 {
                        continue;
                    }
                    pass.set_vertex_buffer(0, vertices.buffer.slice(..));
                    pass.set_index_buffer(indices.buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pooled_bound = false;
                    pass.draw_indexed(0..*index_count, 0, range.clone());
                }
            }
        }
    }

    fn upload_frame(&mut self, frame: &Frame, adapt: f32, rooms: &[Turned], eye_room: Option<usize>) -> Mat4 {
        let (inner_width, inner_height) = inner_size(&self.config, self.scale);
        let (width, height) = (inner_width as f32, inner_height as f32);
        let (out_width, out_height) = (self.config.width as f32, self.config.height as f32);
        let view_proj = frame.camera.projection(width / height) * frame.camera.view();
        let lights: Vec<GpuLight> = frame
            .lights
            .iter()
            .take(MAX_LIGHTS)
            .map(|l| GpuLight { position: l.position.extend(l.radius), color: l.color.extend(l.intensity) })
            .collect();

        let globals = Globals {
            view_proj,
            inv_view_proj: view_proj.inverse(),
            light_view_proj: self.shadow_view_proj,
            prev_view_proj: self.prev_view_proj,
            camera_pos: frame.camera.position.extend(1.0),
            sun_dir: frame.sun.direction.normalize().extend(frame.sun.intensity),
            sun_color: frame.sun.color.extend(frame.sun.ambient),
            screen: Vec4::new(width, height, 1.0 / width, 1.0 / height),
            params: Vec4::new(lights.len() as f32, frame.time, self.srgb_surface as u32 as f32, self.exposure),
            output: Vec4::new(out_width, out_height, 1.0 / out_width, 1.0 / out_height),
            features: Vec4::new(
                self.bloom_enabled as u32 as f32,
                self.cascaded_shadows_enabled as u32 as f32,
                self.ssao_enabled as u32 as f32,
                (self.reflections_enabled && self.history_valid) as u32 as f32,
            ),
            adapt: Vec4::new(
                if self.adaptive_exposure_enabled { adapt } else { 0.0 },
                self.adaptive_exposure_enabled as u32 as f32,
                (self.antialiasing_enabled && inner_width <= self.config.width) as u32 as f32,
                self.film_clock,
            ),
            depths: Vec4::new(frame.camera.near, frame.camera.far / (frame.camera.far - frame.camera.near), 0.0, 0.0),
            sky_light: self.sky.light.map(|light| light.extend(0.0)),
            indoors: Vec4::new(rooms.len() as f32, eye_room.map_or(0.0, |k| k as f32 + 1.0), 0.0, 0.0),
            rooms: std::array::from_fn(|k| {
                let Some(turned) = rooms.get(k) else { return GpuRoom::default() };
                let (r, middle) = (turned.lit(), turned.middle());
                let turn = Vec4::new(turned.turn.cos(), turned.turn.sin(), middle.x, middle.z);
                GpuRoom { low: r.low.extend(r.light), high: r.high.extend(r.lamps[1]), color: r.color.extend(r.lamps[0]), turn }
            }),
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        self.prev_view_proj = view_proj;
        if !lights.is_empty() {
            self.queue.write_buffer(&self.lights, 0, bytemuck::cast_slice(&lights));
        }

        // only what's in sight and more than a speck: a massacre leaves thousands
        let planes = frustum_planes(view_proj);
        let eye = frame.camera.position;
        let seen = |d: &&Decal| {
            let (center, radius) = (d.transform.w_axis.truncate(), d.transform.x_axis.truncate().length().max(d.transform.z_axis.truncate().length()) * std::f32::consts::SQRT_2 + d.transform.y_axis.truncate().length());
            radius > center.distance(eye) * SMALLEST_MARK && planes.iter().all(|p| p.truncate().dot(center) + p.w >= -radius)
        };
        let (blood, marks): (Vec<&Decal>, Vec<&Decal>) = frame.decals.iter().filter(seen).partition(|d| d.kind == DecalKind::Blood);
        (self.marks_drawn, self.decals_drawn) = (marks.len() as u32, (marks.len() + blood.len()) as u32);
        let decals: Vec<DecalInstance> = marks
            .into_iter()
            .chain(blood)
            .map(|d| DecalInstance {
                model: d.transform,
                inverse: d.transform.inverse(),
                params: Vec4::new(d.age, d.seed, d.opacity, d.kind as u32 as f32),
                detail: d.detail,
            })
            .collect();
        self.decal_instances.write(&self.device, &self.queue, bytemuck::cast_slice(&decals));

        let particles: Vec<ParticleInstance> = frame
            .particles
            .iter()
            .map(|p| ParticleInstance {
                pos_size: p.position.extend(p.radius),
                velocity: p.velocity.extend(p.softness),
                color: p.color,
            })
            .collect();
        self.particle_instances.write(&self.device, &self.queue, bytemuck::cast_slice(&particles));
        self.ui_instances.write(&self.device, &self.queue, bytemuck::cast_slice(frame.ui));
        view_proj
    }
}

impl Targets {
    #[allow(clippy::too_many_arguments)]
    fn new(
        device: &wgpu::Device,
        (w, h): (u32, u32),
        (out_w, out_h): (u32, u32),
        lighting_layout: &wgpu::BindGroupLayout,
        ao_layout: &wgpu::BindGroupLayout,
        decal_layout: &wgpu::BindGroupLayout,
        post_layout: &wgpu::BindGroupLayout,
        bloom_layout: &wgpu::BindGroupLayout,
        shadow_maps: &wgpu::TextureView,
        shadow_sampler: &wgpu::Sampler,
        lights: &wgpu::Buffer,
    ) -> Targets {
        let albedo = render_target(device, w, h, ALBEDO_FORMAT);
        let normal = render_target(device, w, h, NORMAL_FORMAT);
        let material = render_target(device, w, h, MATERIAL_FORMAT);
        let blood = render_target(device, w, h, BLOOD_FORMAT);
        let depth = render_target(device, w, h, DEPTH_FORMAT);
        let hdr = render_target(device, w, h, HDR_FORMAT);
        let (ao_w, ao_h) = ((w / 2).max(1), (h / 2).max(1));
        let ao = render_target(device, ao_w, ao_h, AO_FORMAT);
        let ao_blurred = render_target(device, ao_w, ao_h, AO_FORMAT);
        let history = render_target(device, ao_w, ao_h, HDR_FORMAT);
        let meter = render_target(device, 1, 1, HDR_FORMAT);
        let meter_rows = render_target(device, METER_GRID, 1, METER_ROWS_FORMAT);
        let ldr = render_target(device, out_w, out_h, LDR_FORMAT);
        // halving from the window's size where the scene is drawn finer, so the glow spreads as far on screen
        let bloom = std::array::from_fn(|level| {
            let divisor = 1u32 << (level + 1);
            render_target(device, (w.min(out_w) / divisor).max(1), (h.min(out_h) / divisor).max(1), HDR_FORMAT)
        });

        let lighting_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lighting"),
            layout: lighting_layout,
            entries: &[
                view(0, &albedo),
                view(1, &normal),
                view(2, &material),
                view(3, &depth),
                view(4, shadow_maps),
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(shadow_sampler) },
                wgpu::BindGroupEntry { binding: 6, resource: lights.as_entire_binding() },
                view(7, &ao_blurred),
                view(8, &history),
                view(9, &blood),
            ],
        });
        let ao_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ao"),
            layout: ao_layout,
            entries: &[view(0, &depth), view(1, &normal), view(2, shadow_maps), wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(shadow_sampler) }, view(4, &ao_blurred)],
        });
        let ao_blur_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ao blur"),
            layout: ao_layout,
            entries: &[view(0, &depth), view(1, &normal), view(2, shadow_maps), wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(shadow_sampler) }, view(4, &ao)],
        });
        let decal_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("decal"),
            layout: decal_layout,
            entries: &[view(0, &depth), view(1, &normal)],
        });
        let post_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: post_layout,
            entries: &[view(0, &hdr), view(1, &bloom[0]), view(2, &meter)],
        });
        let history_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("history"),
            layout: bloom_layout,
            entries: &[view(0, &hdr)],
        });
        let meter_rows_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("meter rows"),
            layout: bloom_layout,
            entries: &[view(0, &history)],
        });
        let meter_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("meter"),
            layout: bloom_layout,
            entries: &[view(0, &meter_rows)],
        });
        let fxaa_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fxaa"),
            layout: bloom_layout,
            entries: &[view(0, &ldr)],
        });
        let bloom_down_bind = std::array::from_fn(|level| {
            let source = if level == 0 { &hdr } else { &bloom[level - 1] };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bloom down"),
                layout: bloom_layout,
                entries: &[view(0, source)],
            })
        });
        let bloom_up_bind = std::array::from_fn(|level| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bloom up"),
                layout: bloom_layout,
                entries: &[view(0, &bloom[level + 1])],
            })
        });
        Targets { albedo, normal, material, blood, depth, hdr, ao, ao_blurred, history, meter, meter_rows, ldr, lighting_bind, ao_bind, ao_blur_bind, decal_bind, post_bind, history_bind, meter_rows_bind, meter_bind, fxaa_bind, bloom, bloom_down_bind, bloom_up_bind }
    }
}

fn view(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}

fn is_transparent(data: &MeshData) -> bool {
    !data.vertices.is_empty() && data.vertices.iter().all(|v| v.surface == crate::mesh::Surface::Glass as u32)
}

fn mesh_bounds(data: &MeshData) -> (Vec3, f32) {
    if data.vertices.is_empty() {
        return (Vec3::ZERO, 0.0);
    }
    let (min, max) = data.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
        let p = Vec3::from(v.position);
        (lo.min(p), hi.max(p))
    });
    let center = (min + max) * 0.5;
    let radius = data
        .vertices
        .iter()
        .map(|v| Vec3::from(v.position).distance_squared(center))
        .fold(0.0f32, f32::max)
        .sqrt();
    (center, radius)
}

/// `boxes` grown to hold `vertices`, each in the box of every bone it goes with (see `GpuMesh::hung`).
fn bone_boxes(boxes: Option<&[(Vec3, Vec3)]>, vertices: &[Vertex]) -> Option<Vec<(Vec3, Vec3)>> {
    let mut boxes = boxes?.to_vec();
    for v in vertices {
        let p = Vec3::from(v.position);
        let goes = [true, v.weights[0] > 0.0, v.weights[1] > 0.0];
        for (&bone, _) in v.bones.iter().zip(goes).filter(|&(_, goes)| goes) {
            let bone = bone as usize;
            if bone >= MOST_BONES {
                return None;
            }
            if boxes.len() <= bone {
                boxes.resize(bone + 1, (Vec3::MAX, Vec3::MIN));
            }
            boxes[bone] = (boxes[bone].0.min(p), boxes[bone].1.max(p));
        }
    }
    Some(boxes)
}

/// The ball a skinned mesh is within with its bones as they are now: the box of the vertices that go with each bone,
/// moved with it, plus the swelling that can push skin out past them. A vertex that goes with more than one bone is
/// blended between where each puts it, so it's still inside the ball round them all. None if the mesh goes with a bone
/// it hasn't been given.
fn hung_bounds(boxes: &[(Vec3, Vec3)], bones: &[Mat4]) -> Option<(Vec3, f32)> {
    let mut balls = Vec::with_capacity(boxes.len());
    for (bone, &(min, max)) in boxes.iter().enumerate().filter(|(_, (min, max))| min.x <= max.x) {
        balls.push(world_bounds(bones.get(bone)?, ((min + max) * 0.5, (max - min).length() * 0.5 + SWELLING)));
    }
    let (min, max) = balls.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &(center, radius)| (lo.min(center - radius), hi.max(center + radius)));
    let center = (min + max) * 0.5;
    let radius = balls.iter().map(|&(at, r)| center.distance(at) + r).reduce(f32::max)?;
    Some((center, radius))
}

fn frustum_planes(m: Mat4) -> [Vec4; 6] {
    let (r0, r1, r2, r3) = (m.row(0), m.row(1), m.row(2), m.row(3));
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2].map(|p| {
        let len = p.truncate().length();
        if len > 0.0 { p / len } else { p }
    })
}

/// Where a mesh's bounding sphere ends up, and how big.
fn world_bounds(transform: &Mat4, bounds: (Vec3, f32)) -> (Vec3, f32) {
    let center = transform.transform_point3(bounds.0);
    let scale = transform
        .x_axis
        .truncate()
        .length_squared()
        .max(transform.y_axis.truncate().length_squared())
        .max(transform.z_axis.truncate().length_squared())
        .sqrt();
    (center, bounds.1 * scale)
}

fn upload_decal_mesh(device: &wgpu::Device, data: &MeshData) -> DecalMesh {
    DecalMesh {
        vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&data.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        }),
        indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&data.indices),
            usage: wgpu::BufferUsages::INDEX,
        }),
        index_count: data.indices.len() as u32,
    }
}

fn batch_by_mesh(meshes: impl Iterator<Item = MeshId>, base: u32) -> Vec<(MeshId, std::ops::Range<u32>)> {
    let mut batches: Vec<(MeshId, std::ops::Range<u32>)> = Vec::new();
    for (i, mesh) in meshes.enumerate() {
        let idx = base + i as u32;
        match batches.last_mut() {
            Some((id, range)) if *id == mesh => range.end = idx + 1,
            _ => batches.push((mesh, idx..idx + 1)),
        }
    }
    batches
}

/// Ortho shadow box `radius` round `center`, snapped to shadow texels so edges don't crawl as you move.
fn shadow_matrix(center: Vec3, sun_dir: Vec3, radius: f32) -> Mat4 {
    let dir = sun_dir.normalize();
    let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let view = Mat4::look_at_rh(center + dir * 150.0, center, up);
    let proj = Mat4::orthographic_rh(-radius, radius, -radius, radius, 1.0, 300.0);
    let view_proj = proj * view;

    let texel = 2.0 / SHADOW_SIZE as f32;
    let origin = view_proj.project_point3(Vec3::ZERO).truncate();
    let offset: Vec2 = (origin / texel).round() * texel - origin;
    Mat4::from_translation(offset.extend(0.0)) * view_proj
}

/// Looking straight down on what's round `center`: from the sky, or from just under `ceiling`, where a room's light comes from.
fn overhead_shadow_matrix(center: Vec3, ceiling: Option<f32>) -> Mat4 {
    const UP: f32 = 150.0;
    let view = Mat4::look_at_rh(center + Vec3::Y * UP, center, Vec3::Z);
    let near = ceiling.map_or(1.0, |ceiling| center.y + UP - (ceiling - 0.12));
    let view_proj = Mat4::orthographic_rh(-40.0, 40.0, -40.0, 40.0, near, 300.0) * view;
    let texel = 2.0 / SHADOW_SIZE as f32;
    let origin = view_proj.project_point3(Vec3::ZERO).truncate();
    let offset: Vec2 = (origin / texel).round() * texel - origin;
    Mat4::from_translation(offset.extend(0.0)) * view_proj
}

fn clear_color(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        resolve_target: None,
        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
    })
}

fn load_color(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        resolve_target: None,
        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
    })
}

fn clear_depth(view: &wgpu::TextureView) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
        stencil_ops: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skinned_mesh_stays_inside_the_ball_its_bones_give_it_however_they_bend() {
        // an arm 0.6 m long on two bones, 4 cm round, going from the upper arm to the forearm across the elbow
        let mut mesh = MeshData::default();
        for k in 0..=20 {
            let along = k as f32 * 0.03;
            let forearm = ((along - 0.25) / 0.1).clamp(0.0, 1.0);
            for turn in [0.0f32, 2.1, 4.2] {
                let at = Vec3::new(along, 0.04 * turn.cos(), 0.04 * turn.sin());
                mesh.add_skinned_vertex(at, at, Vec3::Y, Material::SKIN, [0, 1, 0], [forearm, 0.0]);
            }
        }
        let boxes = bone_boxes(Some(&[]), &mesh.vertices).unwrap();
        // the upper arm turned and moved off, the forearm bent a right angle at the elbow
        let upper = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(0.7), Vec3::new(3.0, 1.2, -2.0));
        let elbow = Vec3::new(0.3, 0.0, 0.0);
        let bones = [upper, upper * Mat4::from_translation(elbow) * Mat4::from_rotation_z(1.6) * Mat4::from_translation(-elbow)];
        let (center, radius) = hung_bounds(&boxes, &bones).unwrap();
        for v in &mesh.vertices {
            let rest = Vec3::from(v.position).extend(1.0);
            let at = (bones[0] * rest * (1.0 - v.weights[0]) + bones[1] * rest * v.weights[0]).truncate();
            assert!(at.distance(center) <= radius, "{at} is outside the ball {radius} m round {center}");
        }
        // and it's the arm's, not the world's: what's out of sight can still be left out
        assert!(radius < 0.5, "a ball of {radius} m round a bent arm 0.6 m long");
        // a vertex naming a bone no mesh has, as a hole's lining does, leaves its mesh to be drawn wherever it is
        assert!(bone_boxes(Some(&[]), &[Vertex { bones: [u32::MAX; 3], ..mesh.vertices[0] }]).is_none());
    }

    #[test]
    fn a_doorway_between_two_rooms_is_lit_all_the_way_through() {
        // `room_share` and the last line of `room_light` in common.wgsl
        let share = |r: &Room, p: Vec3| {
            let (low, high) = (p - r.low, r.high - p);
            let t = ((low.x.min(high.x).min(low.z).min(high.z) + 0.25) / 0.5).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let room = |low: (f32, f32), high: (f32, f32)| Room {
            low: Vec3::new(low.0, 0.0, low.1),
            high: Vec3::new(high.0, 3.0, high.1),
            color: Vec3::ONE,
            light: 1.0,
            lamps: [0.0, 2.0],
            hung: 2.9,
        };
        let shop = room((0.0, 0.0), (10.0, 20.0));
        for thick in [0.1, 0.2, 0.3, 0.45, 0.6] {
            let mall = Room { light: 0.5, ..room((10.0 + thick, 5.0), (30.0, 15.0)) };
            let wall = Turned { room: inside_wall(&mall, &shop).unwrap(), turn: 0.0, in_wall: true };
            let all = [shop, mall, wall.lit()];
            for k in 0..=20 {
                let p = Vec3::new(10.0 + thick * k as f32 / 20.0, 1.0, 10.0);
                let lit = (all.iter().map(|r| share(r, p)).sum::<f32>() * 2.0).min(1.0);
                assert!(lit > 0.9, "{:.2} m into a wall {thick} m thick it's lit {lit:.2}", p.x - 10.0);
            }
            // the wall's own faces are lit by the room they're in, and nothing's lit where the mall isn't alongside
            assert!(share(&wall.lit(), Vec3::new(10.0, 1.0, 10.0)) < 0.07);
            assert_eq!(share(&wall.lit(), Vec3::new(10.0 + 0.5 * thick, 1.0, 4.7)), 0.0);
        }
        // not two rooms side by side along a street, two a lane apart, or two that meet at a corner
        assert!(inside_wall(&shop, &room((0.0, 20.0), (10.0, 30.0))).is_none());
        assert!(inside_wall(&shop, &room((12.0, 0.0), (20.0, 20.0))).is_none());
        assert!(inside_wall(&shop, &room((10.3, 20.3), (20.0, 30.0))).is_none());
        // whoever's in the doorway is in the nearer room, not in neither
        let mall = room((10.45, 5.0), (30.0, 15.0));
        let square = |room: Room, in_wall: bool| Turned { room, turn: 0.0, in_wall };
        let rooms = [square(shop, false), square(mall, false), square(inside_wall(&shop, &mall).unwrap(), true)];
        assert_eq!(room_of_the_eye(&rooms, Vec3::new(10.15, 1.6, 10.0)), Some(0));
        assert_eq!(room_of_the_eye(&rooms, Vec3::new(10.3, 1.6, 10.0)), Some(1));
        assert_eq!(room_of_the_eye(&rooms, Vec3::new(10.2, 1.6, 30.0)), None);
    }
}
