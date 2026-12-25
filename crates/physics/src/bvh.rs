use crate::arena::Handle;
use glam::Vec3;

/// Bounding volume tree over body AABBs, rebuilt every step. Keeps raycasts (bullets, thousands
/// of blood droplets) from touching every body in the world.
#[derive(Default)]
pub(crate) struct Bvh {
    nodes: Vec<Node>,
    items: Vec<Item>,
    /// Infinite planes and anything else without a finite box.
    unbounded: Vec<Handle>,
    /// Bodies added since the last rebuild.
    pub unindexed: Vec<Handle>,
    /// Bodies put in since the last rebuild, with their boxes, and a tree of their own over them (see `arrange`).
    extra: Vec<Item>,
    extra_nodes: Vec<Node>,
    /// Those of whole pieces of the world that come and go in one (see `World::lay`), by number. A rebuild leaves them be.
    pieces: Vec<Option<Tree>>,
    /// A tree over those, by number: asking each of a few dozen in turn cost every drop of blood a microsecond a step.
    over: Tree,
}

/// A tree over things that don't move, made apart from the world they go in. Until it's put there its handles are only where
/// each of them is in a list.
#[derive(Default)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
    items: Vec<Item>,
}

impl Tree {
    pub fn new(boxes: impl Iterator<Item = (Vec3, Vec3)>) -> Tree {
        Tree::of(boxes.enumerate())
    }

    fn of(boxes: impl Iterator<Item = (usize, (Vec3, Vec3))>) -> Tree {
        let mut items: Vec<Item> = boxes.map(|(k, (min, max))| Item { handle: Handle::from_bits(k as u64), min, max }).collect();
        Tree { nodes: tree(&mut items), items }
    }

    /// Calls `visit` with where in the list everything is whose box overlaps `[min, max]`.
    pub fn query_box(&self, min: Vec3, max: Vec3, mut visit: impl FnMut(usize)) {
        boxed(&self.nodes, &self.items, min, max, |k| visit(self.items[k].handle.to_bits() as usize));
    }
}

#[derive(Clone, Copy)]
struct Item {
    handle: Handle,
    min: Vec3,
    max: Vec3,
}

#[derive(Clone, Copy)]
struct Node {
    min: Vec3,
    max: Vec3,
    /// Leaf: first item. Inner: index of the left child (right is left + 1).
    start: u32,
    count: u32,
}

const LEAF_SIZE: usize = 4;

/// How many nodes a look down the tree can have waiting at once. Each split halves what's under it, so the tree is no
/// deeper than 32 for any count of bodies there could be, and going down it never leaves more than one node waiting
/// for each level passed: kept on the stack, not allocated for each of the thousands of rays and boxes a step looks
/// for, from every core at once.
const DEEPEST: usize = 64;

impl Bvh {
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.items.clear();
        self.unbounded.clear();
        self.unindexed.clear();
        self.extra.clear();
        self.extra_nodes.clear();
        self.pieces.clear();
        self.over = Tree::default();
    }

    /// Adds a body without rebuilding. It isn't found until `arrange` has been called.
    pub fn insert(&mut self, handle: Handle, (min, max): (Vec3, Vec3)) {
        if min.is_finite() && max.is_finite() {
            self.extra.push(Item { handle, min, max });
        } else {
            self.unbounded.push(handle);
        }
    }

    /// How many bodies `insert` has added since the last rebuild.
    pub fn inserted(&self) -> usize {
        self.extra.len()
    }

    /// Makes the tree over what's been put in since the last rebuild: a few tens of microseconds for a few hundred.
    pub fn arrange(&mut self) {
        self.unindexed.clear();
        self.extra_nodes = tree(&mut self.extra);
    }

    /// Puts a whole tree in, of the bodies its places in a list stand for in `handles`, and says which it is.
    pub fn put_in(&mut self, mut piece: Tree, handles: &[Handle]) -> usize {
        for item in &mut piece.items {
            item.handle = handles[item.handle.to_bits() as usize];
        }
        let free = self.pieces.iter().position(Option::is_none).unwrap_or_else(|| {
            self.pieces.push(None);
            self.pieces.len() - 1
        });
        self.pieces[free] = Some(piece);
        self.arrange_pieces();
        free
    }

    fn arrange_pieces(&mut self) {
        let round = |(k, piece): (usize, &Option<Tree>)| piece.as_ref()?.nodes.first().map(|node| (k, (node.min, node.max)));
        self.over = Tree::of(self.pieces.iter().enumerate().filter_map(round));
    }

    pub fn take_out(&mut self, piece: usize) -> Vec<Handle> {
        let gone = self.pieces.get_mut(piece).and_then(Option::take).unwrap_or_default();
        self.arrange_pieces();
        gone.items.into_iter().map(|item| item.handle).collect()
    }

    /// Starts again but for the pieces that were put in whole.
    pub fn rebuild(&mut self, boxes: impl Iterator<Item = (Handle, (Vec3, Vec3))>) {
        let (pieces, over) = (std::mem::take(&mut self.pieces), std::mem::take(&mut self.over));
        *self = Bvh { pieces, over, ..Bvh::build(boxes) };
    }

    /// Has a body never found by the box `min` to `max` it was put in with again.
    pub fn forget(&mut self, handle: Handle, (min, max): (Vec3, Vec3)) {
        let Bvh { nodes, items, extra, extra_nodes, pieces, .. } = self;
        let pieces = pieces.iter_mut().flatten().map(|piece| (&piece.nodes, &mut piece.items));
        for (nodes, items) in [(&*nodes, items), (&*extra_nodes, extra)].into_iter().chain(pieces) {
            let mut at = None;
            boxed(nodes, items, min, max, |k| at = at.or((items[k].handle == handle).then_some(k)));
            if let Some(k) = at {
                // a point farther off than anything: a ray would go into a box turned inside out
                (items[k].min, items[k].max) = (Vec3::MAX, Vec3::MAX);
            }
        }
    }

    pub fn build(boxes: impl Iterator<Item = (Handle, (Vec3, Vec3))>) -> Bvh {
        let mut bvh = Bvh::default();
        for (handle, (min, max)) in boxes {
            if min.is_finite() && max.is_finite() {
                bvh.items.push(Item { handle, min, max });
            } else {
                bvh.unbounded.push(handle);
            }
        }
        bvh.nodes = tree(&mut bvh.items);
        bvh
    }

    /// Calls `visit` for every body whose box the ray reaches within the current limit.
    /// `visit` returns the hit distance when it finds one, which shortens the limit.
    pub fn ray(&self, origin: Vec3, dir: Vec3, max_distance: f32, mut visit: impl FnMut(Handle, f32) -> Option<f32>) {
        let inv_dir = dir.recip();
        let mut limit = max_distance;
        for &h in self.unbounded.iter().chain(&self.unindexed) {
            if let Some(t) = visit(h, limit) {
                limit = limit.min(t);
            }
        }
        for (nodes, items) in [(&self.extra_nodes, &self.extra), (&self.nodes, &self.items)] {
            crossed(nodes, items, origin, inv_dir, &mut limit, &mut visit);
        }
        let mut within = limit;
        crossed(&self.over.nodes, &self.over.items, origin, inv_dir, &mut within, &mut |piece, _| {
            let piece = self.pieces[piece.index()].as_ref()?;
            crossed(&piece.nodes, &piece.items, origin, inv_dir, &mut limit, &mut visit);
            Some(limit)
        });
    }

    /// Calls `visit` for every body whose box overlaps `[min, max]`.
    pub fn query_box(&self, min: Vec3, max: Vec3, mut visit: impl FnMut(Handle)) {
        for &h in self.unbounded.iter().chain(&self.unindexed) {
            visit(h);
        }
        boxed(&self.extra_nodes, &self.extra, min, max, |k| visit(self.extra[k].handle));
        boxed(&self.nodes, &self.items, min, max, |k| visit(self.items[k].handle));
        boxed(&self.over.nodes, &self.over.items, min, max, |k| {
            if let Some(piece) = &self.pieces[self.over.items[k].handle.index()] {
                boxed(&piece.nodes, &piece.items, min, max, |k| visit(piece.items[k].handle));
            }
        });
    }
}

/// Calls `visit` for each of `items` whose box a ray goes through within `limit`, which what it gives back shortens.
fn crossed(nodes: &[Node], items: &[Item], origin: Vec3, inv_dir: Vec3, limit: &mut f32, visit: &mut impl FnMut(Handle, f32) -> Option<f32>) {
    let (mut stack, mut waiting) = ([0u32; DEEPEST], !nodes.is_empty() as usize);
    while waiting > 0 {
        waiting -= 1;
        let node = &nodes[stack[waiting] as usize];
        if !ray_hits_box(origin, inv_dir, node.min, node.max, *limit) {
            continue;
        }
        if node.count == 0 {
            (stack[waiting], stack[waiting + 1]) = (node.start, node.start + 1);
            waiting += 2;
            continue;
        }
        for item in &items[node.start as usize..(node.start + node.count) as usize] {
            if ray_hits_box(origin, inv_dir, item.min, item.max, *limit) {
                if let Some(t) = visit(item.handle, *limit) {
                    *limit = limit.min(t);
                }
            }
        }
    }
}

/// Calls `visit` with which of `items` have boxes that overlap `[min, max]`.
fn boxed(nodes: &[Node], items: &[Item], min: Vec3, max: Vec3, mut visit: impl FnMut(usize)) {
    let (mut stack, mut waiting) = ([0u32; DEEPEST], !nodes.is_empty() as usize);
    while waiting > 0 {
        waiting -= 1;
        let node = &nodes[stack[waiting] as usize];
        if !node.min.cmple(max).all() || !node.max.cmpge(min).all() {
            continue;
        }
        if node.count == 0 {
            (stack[waiting], stack[waiting + 1]) = (node.start, node.start + 1);
            waiting += 2;
            continue;
        }
        let leaf = node.start as usize..(node.start + node.count) as usize;
        for (k, item) in leaf.clone().zip(&items[leaf]) {
            if item.min.cmple(max).all() && item.max.cmpge(min).all() {
                visit(k);
            }
        }
    }
}

fn tree(items: &mut [Item]) -> Vec<Node> {
    let mut nodes = Vec::new();
    if !items.is_empty() {
        nodes.push(Node { min: Vec3::ZERO, max: Vec3::ZERO, start: 0, count: 0 });
        nodes[0] = split(items, 0, &mut nodes);
    }
    nodes
}

/// Items below this many are split on one thread; a rebuild of a whole world's resting bodies
/// takes about 10 ms there (measured, 45,000 bodies).
const PARALLEL_FROM: usize = 4096;

/// The node for `items`, which sit at `offset` in the whole list, with the nodes under it put at the end of `nodes`:
/// its two children next to each other, as `query_box` expects, then everything under the first and then everything
/// under the second, in the same way. A node's children are found by where they are in `nodes`, so halves built apart
/// (side by side, when there are many) are moved along by where they go when they're put in. Every node going straight
/// into the one list matters: with a list of its own for each node, rebuilding a town's 24,000 resting bodies took
/// 4 ms where it takes 2.5.
fn split(items: &mut [Item], offset: usize, nodes: &mut Vec<Node>) -> Node {
    let (min, max) = items.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), i| (lo.min(i.min), hi.max(i.max)));
    if items.len() <= LEAF_SIZE {
        return Node { min, max, start: offset as u32, count: items.len() as u32 };
    }

    let center = |i: &Item| i.min + i.max;
    let (lo, hi) = items.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), i| (lo.min(center(i)), hi.max(center(i))));
    let extent = hi - lo;
    let axis = if extent.x >= extent.y && extent.x >= extent.z { 0 } else if extent.y >= extent.z { 1 } else { 2 };
    let mid = items.len() / 2;
    items.select_nth_unstable_by(mid, |a, b| center(a)[axis].total_cmp(&center(b)[axis]));

    let (front, back) = items.split_at_mut(mid);
    let children = nodes.len();
    if front.len() + back.len() >= PARALLEL_FROM {
        let apart = |items: &mut [Item], offset| {
            let mut under = Vec::new();
            (split(items, offset, &mut under), under)
        };
        let ((left, left_under), (right, right_under)) = rayon::join(|| apart(front, offset), || apart(back, offset + mid));
        let (left_at, right_at) = (children + 2, children + 2 + left_under.len());
        let moved = |node: Node, by: usize| if node.count == 0 { Node { start: node.start + by as u32, ..node } } else { node };
        nodes.extend([moved(left, left_at), moved(right, right_at)]);
        nodes.extend(left_under.into_iter().map(|node| moved(node, left_at)));
        nodes.extend(right_under.into_iter().map(|node| moved(node, right_at)));
    } else {
        nodes.extend([Node { min, max, start: 0, count: 0 }; 2]);
        let left = split(front, offset, nodes);
        let right = split(back, offset + mid, nodes);
        (nodes[children], nodes[children + 1]) = (left, right);
    }
    Node { min, max, start: children as u32, count: 0 }
}

fn ray_hits_box(origin: Vec3, inv_dir: Vec3, min: Vec3, max: Vec3, limit: f32) -> bool {
    let t1 = (min - origin) * inv_dir;
    let t2 = (max - origin) * inv_dir;
    let near = t1.min(t2).max_element();
    let far = t1.max(t2).min_element();
    near <= far && far >= 0.0 && near <= limit
}

#[cfg(test)]
mod tests {
    use super::*;


    /// A tree big enough to be built in parallel answers a box query with exactly the bodies whose boxes overlap it.
    #[test]
    fn large_tree_finds_what_a_scan_finds() {
        let boxes: Vec<(Handle, (Vec3, Vec3))> = (0..20_000u64)
            .map(|i| {
                let at = Vec3::new((i * 37 % 211) as f32, (i * 91 % 53) as f32, (i * 17 % 307) as f32);
                (Handle::from_bits(i), (at, at + Vec3::new(0.5, 1.0 + (i % 3) as f32, 0.8)))
            })
            .collect();
        let bvh = Bvh::build(boxes.iter().copied());
        for (lo, hi) in [(Vec3::new(10.0, 0.0, 20.0), Vec3::new(30.0, 60.0, 70.0)), (Vec3::splat(-5.0), Vec3::splat(400.0)), (Vec3::new(100.0, 10.0, 100.0), Vec3::new(101.0, 11.0, 101.0))] {
            let mut found = Vec::new();
            bvh.query_box(lo, hi, |h| found.push(h));
            found.sort_unstable();
            let mut expected: Vec<Handle> = boxes.iter().filter(|(_, (a, b))| a.cmple(hi).all() && b.cmpge(lo).all()).map(|(h, _)| *h).collect();
            expected.sort_unstable();
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn what_is_put_in_beside_the_tree_is_found_and_what_is_forgotten_is_not() {
        let place = |i: u64| {
            let at = Vec3::new((i * 37 % 211) as f32, (i * 91 % 53) as f32, (i * 17 % 307) as f32);
            (at, at + 0.7)
        };
        let mut bvh = Bvh::build((0..3000).map(|i| (Handle::from_bits(i), place(i))));
        (3000..3400).for_each(|i| bvh.insert(Handle::from_bits(i), place(i)));
        bvh.arrange();
        for i in [5, 2999, 3000, 3399] {
            bvh.forget(Handle::from_bits(i), place(i));
        }
        for i in 0..3400u64 {
            let (min, max) = place(i);
            let (mut boxed, mut rayed) = (Vec::new(), Vec::new());
            bvh.query_box(min, max, |h| boxed.push(h));
            bvh.ray(min - Vec3::X + 0.35, Vec3::X, 2.0, |h, _| {
                rayed.push(h);
                None
            });
            let there = ![5, 2999, 3000, 3399].contains(&i);
            assert_eq!((boxed.contains(&Handle::from_bits(i)), rayed.contains(&Handle::from_bits(i))), (there, there), "{i}");
        }
    }
}
