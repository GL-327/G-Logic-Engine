//! Rigid body physics: SAT collision for spheres/hulls/planes, a substepped soft-constraint
//! solver, ball joints with cone limits and breaking, raycasts and Voronoi fracture.

mod arena;
mod body;
mod bvh;
mod collide;
pub mod fracture;
mod group;
mod hull;
mod joint;
mod ray;
mod rng;
mod soft;
mod solver;
mod world;

pub use arena::{Arena, Handle};
pub use body::{Body, BodyHandle, BodyKind, Shape};
pub use fracture::{chunk_from, clip_polyhedron, scatter_sites, voronoi, Chunk, Cracking, Divided, Fragment, Part};
pub use glam;
pub use group::{Group, GroupHandle, MemberMotion, Motion, Substep};
pub use hull::{Edge, Face, Hull, MassProps, Polygon};
pub use joint::{BrokenJoint, Joint, JointDesc, JointHandle, JointKind, SwingLimit};
pub use ray::RayHit;
pub use rng::Rng;
pub use soft::{Attachment, Layer, SoftBody, SoftBodyHandle, SoftEdge, SoftNode, Tet};
pub use world::{ContactEvent, Laid, StepTimes, World};

/// std's maps and sets are keyed by chance for each process, so walking one would make a run impossible to repeat.
pub type HashMap<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<QuickHasher>>;
pub type HashSet<K> = std::collections::HashSet<K, std::hash::BuildHasherDefault<QuickHasher>>;

/// Hashes handles, cells of grids and other small keys nobody picks to clash. Thousands are looked up in a step, and std's own
/// hasher, which guards against keys that are picked to, takes ten times as long over each.
#[derive(Default)]
pub struct QuickHasher(u64);

impl std::hash::Hasher for QuickHasher {
    fn finish(&self) -> u64 {
        // the maps go by the top bits as well as the bottom ones
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(n as u64);
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(n as u64);
    }

    fn write_i32(&mut self, n: i32) {
        self.write_u64(n as u32 as u64);
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}
