//! Blood lying on people, as the card looks it up: how deep it is at the corners of small cells of a person's standing
//! frame, in blocks of them wherever there's any. A pixel of skin or cloth finds the block it's in through a table of
//! what each block is and whose, so blood costs nothing where there is none, and only the blocks that change are sent.
//! What it's on is drawn as it was: blood running down someone never means building their skin again.

use crate::renderer::MeshId;
use glam::IVec3;

/// How wide a cell is, m, and how many of them a block has along each side. A block keeps one more corner than that each
/// way, its neighbours' first, so what's between corners is always between those of one block. Keep in step with
/// `film` in gbuffer.wgsl.
pub const FILM_CELL: f32 = 0.0015;
pub const FILM_CELLS: i32 = 7;
const SIDE: usize = FILM_CELLS as usize + 1;
/// The corners of a block, x fastest and then y: how deep the blood is there in the low byte, in 255ths of `FILM_DEEP`,
/// and when it last got wetter in the high one (see `Renderer::film_clock`).
pub type FilmBlock = [u16; SIDE * SIDE * SIDE];
/// The deepest blood that's told, m, and the share of that under which there's too little to stand on skin and it isn't
/// drawn: where what's kept passes that is the blood's edge.
pub const FILM_DEEP: f32 = 0.0022;
pub const FILM_EDGE: f32 = 0.12;

/// Blocks there's room for, a kilobyte each: someone soaked from head to foot takes about ten thousand, someone bleeding
/// from a wound or two a few hundred. The table they're found by is kept three quarters empty, so a block is at most a
/// few places on from where it's looked for first.
const BLOCKS: u32 = 16384;
const TABLE: usize = 65536;
const FURTHEST: usize = 16;

pub(crate) struct Films {
    pub(crate) table: wgpu::Buffer,
    pub(crate) blocks: wgpu::Buffer,
    /// What each place in the table has: whose and where (see `key`), 0 for nobody's, and which block it is.
    places: Vec<[u32; 2]>,
    free: Vec<u32>,
    /// The meshes drawn with someone's blood on them, and whose.
    worn: Vec<(MeshId, u32)>,
    /// Blocks to be sent with the next frame, all together: somebody bleeding changes hundreds, and sending each by itself
    /// took several times as long.
    waiting: Vec<(u32, FilmBlock)>,
}

/// One number for whose block it is and where, never 0. None if it's further out than anyone reaches.
fn key(who: u32, block: IVec3) -> Option<u32> {
    let at = block + IVec3::new(128, 8, 32);
    let within = at.cmpge(IVec3::ZERO).all() && at.x < 256 && at.y < 256 && at.z < 64 && (1..1024).contains(&who);
    within.then_some(who << 22 | (at.x as u32) << 14 | (at.y as u32) << 6 | at.z as u32)
}

fn place(key: u32) -> usize {
    (key.wrapping_mul(2_654_435_761) >> 16) as usize
}

impl Films {
    pub(crate) fn new(device: &wgpu::Device) -> Films {
        let buffer = |label, size| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Films {
            table: buffer("film table", (TABLE * 8) as u64),
            blocks: buffer("film blocks", BLOCKS as u64 * size_of::<FilmBlock>() as u64),
            places: vec![[0; 2]; TABLE],
            free: (0..BLOCKS).rev().collect(),
            worn: Vec::new(),
            waiting: Vec::new(),
        }
    }

    /// Whose blood each of `count` meshes is drawn with, by their ids: 0 for nobody's.
    pub(crate) fn by_mesh(&self, count: usize) -> Vec<u32> {
        let mut whose = vec![0; count];
        for &(mesh, who) in &self.worn {
            if let Some(slot) = whose.get_mut(mesh.index()) {
                *slot = who;
            }
        }
        whose
    }

    pub(crate) fn wear(&mut self, mesh: MeshId, who: u32) {
        match self.worn.iter_mut().find(|w| w.0 == mesh) {
            Some(w) => w.1 = who,
            None => self.worn.push((mesh, who)),
        }
    }

    /// `mesh` has gone. The blood of whoever nothing is drawn of any more goes with it.
    pub(crate) fn remove(&mut self, queue: &wgpu::Queue, mesh: MeshId) {
        let Some(k) = self.worn.iter().position(|w| w.0 == mesh) else { return };
        let who = self.worn.swap_remove(k).1;
        if self.worn.iter().any(|w| w.1 == who) {
            return;
        }
        // those left are put in afresh: a gap in the table would hide whatever had been put on past it
        let kept: Vec<[u32; 2]> = self.places.iter().copied().filter(|p| p[0] != 0 && p[0] >> 22 != who).collect();
        self.free.extend(self.places.iter().filter(|p| p[0] >> 22 == who).map(|p| p[1]));
        self.places.fill([0; 2]);
        for entry in kept {
            if let Some(at) = self.find(entry[0]) {
                self.places[at] = entry;
            }
        }
        queue.write_buffer(&self.table, 0, bytemuck::cast_slice(&self.places));
    }

    /// Where `key` is in the table, or the empty place it would go.
    fn find(&self, key: u32) -> Option<usize> {
        (0..FURTHEST).map(|k| (place(key) + k) % TABLE).find(|&at| self.places[at][0] == key || self.places[at][0] == 0)
    }

    /// Sends one block of `who`'s blood. With no room left it isn't drawn.
    pub(crate) fn write(&mut self, queue: &wgpu::Queue, who: u32, block: IVec3, corners: &FilmBlock) {
        let Some((key, at)) = key(who, block).and_then(|key| Some((key, self.find(key)?))) else { return };
        if self.places[at][0] == 0 {
            let Some(free) = self.free.pop() else { return };
            self.places[at] = [key, free];
            queue.write_buffer(&self.table, (at * 8) as u64, bytemuck::cast_slice(&self.places[at]));
        }
        self.waiting.push((self.places[at][1], *corners));
    }

    /// Has what's waiting copied to where it goes, the last there is for each place, and those that lie together as one: a copy
    /// for each of a few hundred was 2 ms a frame of anybody bleeding hard.
    pub(crate) fn send(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
        if self.waiting.is_empty() {
            return;
        }
        const SIZE: u64 = size_of::<FilmBlock>() as u64;
        // the latest first among those for one place, which are the ones kept
        let mut order: Vec<usize> = (0..self.waiting.len()).rev().collect();
        order.sort_by_key(|&k| self.waiting[k].0);
        order.dedup_by_key(|k| self.waiting[*k].0);
        let blocks: Vec<FilmBlock> = order.iter().map(|&k| self.waiting[k].1).collect();
        let from = device.create_buffer(&wgpu::BufferDescriptor { label: Some("film blocks on their way"), size: blocks.len() as u64 * SIZE, usage: wgpu::BufferUsages::COPY_SRC, mapped_at_creation: true });
        from.slice(..).get_mapped_range_mut().copy_from_slice(bytemuck::cast_slice(&blocks));
        from.unmap();
        let mut k = 0;
        for run in order.chunk_by(|&a, &b| self.waiting[a].0 + 1 == self.waiting[b].0) {
            encoder.copy_buffer_to_buffer(&from, k * SIZE, &self.blocks, self.waiting[run[0]].0 as u64 * SIZE, run.len() as u64 * SIZE);
            k += run.len() as u64;
        }
        self.waiting.clear();
    }
}
