//! Deferred wgpu renderer: sun shadows, G-buffer with procedural surface detail, projected decals,
//! GGX lighting with SSAO and fake subsurface scattering, particles, ACES tonemapping.

mod anatomy;
mod camera;
mod film;
pub mod lettering;
mod mesh;
mod print;
mod renderer;
mod sky;
mod ui;

pub use anatomy::{Anatomy, Bounded, Form, Tissue, fat_depth};
pub use camera::Camera;
pub use film::{FilmBlock, FILM_CELL, FILM_CELLS, FILM_DEEP, FILM_EDGE};
pub use mesh::{Material, MeshData, Surface, Vertex};
pub use print::Print;
pub use ui::{Ui, UiQuad};
pub use renderer::{Decal, DecalKind, DrawItem, Drew, Frame, MadeMesh, MeshId, MeshMaker, PackedMesh, Particle, PointLight, Renderer, Room, Sending, Sun, TINTS};
