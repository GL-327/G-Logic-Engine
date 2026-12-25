use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

/// Picks the procedural detail the G-buffer shader layers on top of the vertex color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Surface {
    Plain = 0,
    Stone = 1,
    Metal = 2,
    Flesh = 3,
    Skin = 4,
    Bone = 5,
    /// Drawn in the transparent pass.
    Glass = 6,
    /// Woven cloth.
    Cloth = 7,
    /// Padded cloth quilted through in diamonds.
    Quilted = 8,
    /// Freshly broken stone, brick, mortar or plaster: sandy and full of grit.
    Broken = 9,
    /// The fired face of a brick.
    Brick = 10,
    /// Car paint: coloured base under clear lacquer.
    Paint = 11,
    /// Bare timber.
    Wood = 12,
    /// Turf and grass blades.
    Grass = 13,
    /// Road tarmac with aggregate stones.
    Asphalt = 14,
    /// Tree and hedge leaves.
    Foliage = 15,
    /// Roof slates laid in courses.
    Slate = 16,
    /// A strand of hair.
    Hair = 17,
    /// Whole walls of stretcher-bond brick, mixed red, orange and burnt, in pale mortar.
    Brickwork = 19,
    /// Buff stone slips in courses of random height and slips of random length.
    Ashlar = 20,
    /// Block paving.
    Setts = 23,
    /// Grey metal rainscreen panels; with metallic 1 in the vertex, slatted shutters.
    Cladding = 24,
    /// A picture (see `Renderer::add_prints`). Its vertices' `rest` is where on it they are, and which it is; `metallic` how
    /// brightly it's lit from behind.
    Print = 18,
    /// Sheet vinyl or polished tile: pale speckle under a shine, trodden dull along the middle of things.
    Vinyl = 21,
    /// Shines by itself: a lamp, a lit letter.
    Lamp = 22,
    // What people wear, each its own cloth made up as one garment is (see `clothes.wgsl`). A point's `rest` is where it is on
    // the standing 1.75 m body, and its normal is longer than 1 by how far inside the garment's edges it is, m.
    /// Shirts and blouses.
    Shirting = 25,
    Jersey = 26,
    /// Polos, and a supermarket's staff's.
    Pique = 27,
    Livery = 28,
    /// Jumpers, hooded tops, zipped fleeces and padded coats.
    Knit = 29,
    Sweat = 30,
    Fleece = 31,
    Puffer = 32,
    Denim = 33,
    /// Smart and work trousers.
    Tailored = 34,
    /// Leggings, hose, underwear and socks.
    Stretch = 35,
    /// Skirts, dresses and aprons.
    Crepe = 36,
    /// An armoured vest.
    Webbing = 37,
    /// Shoes and boots, and trainers.
    Leather = 38,
    Trainer = 39,
    /// Wool coats.
    Melton = 40,
}

impl Surface {
    const ALL: [Surface; 41] = {
        use Surface::*;
        [
            Plain, Stone, Metal, Flesh, Skin, Bone, Glass, Cloth, Quilted, Broken, Brick, Paint, Wood, Grass, Asphalt, Foliage, Slate, Hair, Print, Brickwork, Ashlar, Vinyl, Lamp, Setts,
            Cladding, Shirting, Jersey, Pique, Livery, Knit, Sweat, Fleece, Puffer, Denim, Tailored, Stretch, Crepe, Webbing, Leather, Trainer, Melton,
        ]
    };
}

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub color: Vec3,
    pub roughness: f32,
    pub metallic: f32,
    pub surface: Surface,
}

impl Material {
    pub const fn new(color: Vec3, roughness: f32, metallic: f32, surface: Surface) -> Self {
        Self { color, roughness, metallic, surface }
    }

    /// What this looks like where it's freshly broken: paler than its weathered face, and matte.
    pub fn broken(self) -> Material {
        Material { color: self.color * 1.15, roughness: 1.0, metallic: 0.0, surface: Surface::Broken }
    }

    pub const CONCRETE: Material = Material::new(Vec3::new(0.55, 0.53, 0.5), 0.9, 0.0, Surface::Stone);
    pub const BRICK: Material = Material::new(Vec3::new(0.45, 0.2, 0.14), 0.92, 0.0, Surface::Brick);
    pub const STEEL: Material = Material::new(Vec3::new(0.62, 0.62, 0.64), 0.35, 1.0, Surface::Metal);
    pub const FLESH: Material = Material::new(Vec3::new(0.36, 0.045, 0.035), 0.3, 0.0, Surface::Flesh);
    pub const SKIN: Material = Material::new(Vec3::new(0.78, 0.57, 0.47), 0.5, 0.0, Surface::Skin);
    pub const BONE: Material = Material::new(Vec3::new(0.86, 0.82, 0.72), 0.55, 0.0, Surface::Bone);
    pub const GLASS: Material = Material::new(Vec3::new(0.9, 0.95, 0.93), 0.02, 0.0, Surface::Glass);
    /// Broken glass edges look green and nearly opaque edge-on.
    pub const GLASS_EDGE: Material = Material::new(Vec3::new(0.35, 0.6, 0.5), 0.05, 1.0, Surface::Glass);
    pub const WOOD: Material = Material::new(Vec3::new(0.45, 0.3, 0.18), 0.7, 0.0, Surface::Wood);
    pub const GRASS: Material = Material::new(Vec3::new(0.16, 0.30, 0.08), 0.88, 0.0, Surface::Grass);
    pub const ASPHALT: Material = Material::new(Vec3::new(0.11, 0.115, 0.12), 0.78, 0.0, Surface::Asphalt);
    pub const FOLIAGE: Material = Material::new(Vec3::new(0.18, 0.36, 0.11), 0.78, 0.0, Surface::Foliage);
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub surface: u32,
    /// Where the surface pattern is sampled. The position itself, except on meshes that deform,
    /// which pass where the vertex was at rest so the pattern moves with them.
    pub rest: [f32; 3],
    /// Skinned meshes only (see `Renderer::set_bones`): the bones it hangs from, and how much it goes with the
    /// second and the third.
    pub bones: [u32; 3],
    pub weights: [f32; 2],
}

impl Vertex {
    pub fn material(&self) -> Material {
        let surface = Surface::ALL.into_iter().find(|&surface| surface as u32 == self.surface).unwrap_or(Surface::Plain);
        Material { color: self.color.into(), roughness: self.roughness, metallic: self.metallic, surface }
    }

    /// See `MeshData::add_skinned_vertex`.
    pub fn skinned(position: Vec3, rest: Vec3, normal: Vec3, material: Material, bones: [u32; 3], weights: [f32; 2]) -> Vertex {
        Vertex {
            position: position.to_array(),
            normal: normal.to_array(),
            color: material.color.to_array(),
            roughness: material.roughness,
            metallic: material.metallic,
            surface: material.surface as u32,
            rest: rest.to_array(),
            bones,
            weights,
        }
    }

    /// The same point of a mesh many figures share (see `DrawItem::hangs`), its color one that's multiplied by each
    /// figure's own tint `slot`, 0 to 7. Kept over the third bone's number, which never needs the room.
    pub fn tinted(mut self, slot: u32) -> Vertex {
        self.bones[2] = self.bones[2] & 0xffff | (slot + 1) << 16;
        self
    }

    pub fn set_material(&mut self, material: Material) {
        self.color = material.color.to_array();
        self.roughness = material.roughness;
        self.metallic = material.metallic;
        self.surface = material.surface as u32;
    }

    // `rest` goes after the instance attributes, which take 6 to 12; the bones take 13 and 14
    pub(crate) const ATTRIBUTES: [wgpu::VertexAttribute; 9] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32, 4 => Float32, 5 => Uint32, 15 => Float32x3, 13 => Uint32x3, 14 => Float32x2];

    pub(crate) const POSITION: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];

    /// Just the positions, for passes that need nothing else (decals, whose instances take 6 to 14).
    pub(crate) fn position_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::POSITION }
    }

    pub(crate) fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn add_vertex(&mut self, position: Vec3, normal: Vec3, material: Material) {
        self.add_moved_vertex(position, position, normal, material);
    }

    /// A vertex of a deforming mesh, now at `position`, that was at `rest` when the mesh was built.
    pub fn add_moved_vertex(&mut self, position: Vec3, rest: Vec3, normal: Vec3, material: Material) {
        self.vertices.push(Vertex {
            position: position.to_array(),
            normal: normal.to_array(),
            color: material.color.to_array(),
            roughness: material.roughness,
            metallic: material.metallic,
            surface: material.surface as u32,
            rest: rest.to_array(),
            bones: [0; 3],
            weights: [0.0; 2],
        });
    }

    /// A vertex of a skinned mesh: at `position` in the bones' own space, going `weights` with the second and third of
    /// `bones` and the rest of the way with the first; `rest` is where its surface pattern is sampled.
    pub fn add_skinned_vertex(&mut self, position: Vec3, rest: Vec3, normal: Vec3, material: Material, bones: [u32; 3], weights: [f32; 2]) {
        self.vertices.push(Vertex::skinned(position, rest, normal, material, bones, weights));
    }

    /// Flat-shaded convex polygon, counter-clockwise seen from the front.
    pub fn add_polygon(&mut self, points: &[Vec3], normal: Vec3, material: Material) {
        if points.len() < 3 {
            return;
        }
        let base = self.vertices.len() as u32;
        for &p in points {
            self.add_vertex(p, normal, material);
        }
        for k in 1..points.len() as u32 - 1 {
            self.indices.extend_from_slice(&[base, base + k, base + k + 1]);
        }
    }

    /// Adds another mesh's triangles to this one.
    /// A flat piece of print `print`: four corners in order round it, and where on the print the first and third of them are.
    pub fn add_print(&mut self, corners: [Vec3; 4], print: u32, from: Vec2, to: Vec2, material: Material) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        let base = self.vertices.len() as u32;
        let places = [from, Vec2::new(to.x, from.y), to, Vec2::new(from.x, to.y)];
        for (corner, place) in corners.into_iter().zip(places) {
            self.add_moved_vertex(corner, place.extend(print as f32), normal, material);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    pub fn append(&mut self, other: &MeshData) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    pub fn cuboid(half: Vec3, material: Material) -> MeshData {
        let p = |x: f32, y: f32, z: f32| half * Vec3::new(x, y, z);
        let faces = [
            (Vec3::X, [p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.), p(1., -1., 1.)]),
            (Vec3::NEG_X, [p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.)]),
            (Vec3::Y, [p(-1., 1., -1.), p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.)]),
            (Vec3::NEG_Y, [p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.)]),
            (Vec3::Z, [p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.)]),
            (Vec3::NEG_Z, [p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.), p(1., -1., -1.)]),
        ];
        let mut mesh = MeshData::default();
        for (normal, quad) in faces {
            mesh.add_polygon(&quad, normal, material);
        }
        mesh
    }

    pub fn sphere(radius: f32, segments: u32, rings: u32, material: Material) -> MeshData {
        let mut mesh = MeshData::default();
        for ring in 0..=rings {
            let phi = std::f32::consts::PI * ring as f32 / rings as f32;
            for seg in 0..=segments {
                let theta = std::f32::consts::TAU * seg as f32 / segments as f32;
                let n = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
                mesh.add_vertex(n * radius, n, material);
            }
        }
        let stride = segments + 1;
        for ring in 0..rings {
            for seg in 0..segments {
                let a = ring * stride + seg;
                let b = a + stride;
                mesh.indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
            }
        }
        mesh
    }

    /// A big flat square on the XZ plane facing +Y.
    pub fn ground(half_size: f32, material: Material) -> MeshData {
        let s = half_size;
        let mut mesh = MeshData::default();
        mesh.add_polygon(
            &[Vec3::new(-s, 0.0, -s), Vec3::new(-s, 0.0, s), Vec3::new(s, 0.0, s), Vec3::new(s, 0.0, -s)],
            Vec3::Y,
            material,
        );
        mesh
    }
}
